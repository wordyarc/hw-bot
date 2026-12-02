use anyhow::{Context, anyhow};
use chrono::{DateTime, Utc};
use teloxide::dispatching::dialogue::InMemStorageError;
use teloxide::payloads::AnswerCallbackQuerySetters;
use teloxide::payloads::SendMessageSetters;
use teloxide::types::{CallbackQuery, Message, MessageId, MessageKind, User};
use teloxide::utils::command::{BotCommands, ParseError};

use super::Bot;
use super::HandlerResult;
use super::assignment_files;
use super::assignment_form::TermsStep;
use super::callbacks::{
    self, AdminNav, CallbackAction, FlowAction, InformationalAction, PageTarget, ReplayableAction,
    ScreenAction,
};
use super::context::{ActorChat, BotContext, Chat, Deps, TextStep};
use super::errors::{BotError, finish_handler};
use super::state::{
    ActiveForm, BotDialogue, BotState, FlowState, RestoredMenu, ReviewOrigin, ScreenState,
};
use super::texts;
use super::views::{MenuAction, admin_keyboard, menu_action, send_stale_button, student_keyboard};
use crate::domain::{Role, SubmissionKind, TelegramUserId};
use crate::pagination::{PageRequest, ROSTER_PAGE_SIZE};
use crate::telegram::is_invalid_token;

mod admin;
mod contact;
pub(super) mod home;
pub(super) mod input;
mod registration;
mod review;
mod sandbox;
mod student;
pub(super) mod teacher;

use home::{send_help, show_home, show_profile};
use registration::start_registration;

#[derive(BotCommands, Clone)]
#[command(rename_rule = "lowercase", description = "Доступные команды:")]
pub(super) enum Command {
    #[command(
        description = "🏠 начать работу и открыть меню",
        parse_with = start_payload
    )]
    Start(String),
    #[command(description = "🏠 главное меню")]
    Menu,
    #[command(description = "📚 мои задания")]
    Tasks,
    #[command(description = "⏳ мои работы на проверке")]
    Queue,
    #[command(description = "🗄 архив заданий")]
    Archive,
    #[command(description = "✅ проверить следующую работу")]
    Review,
    #[command(description = "📘 мои предметы")]
    Courses,
    #[command(description = "🛠 раздел администратора")]
    Admin,
    #[command(description = "👤 профиль")]
    Profile,
    #[command(description = "❌ отменить текущее действие")]
    Cancel,
    #[command(description = "❓ помощь")]
    Help,
}

fn start_payload(payload: String) -> Result<(String,), ParseError> {
    Ok((payload,))
}

impl Command {
    fn name(&self) -> &'static str {
        match self {
            Self::Start(_) => "start",
            Self::Menu => "menu",
            Self::Tasks => "tasks",
            Self::Queue => "queue",
            Self::Archive => "archive",
            Self::Review => "review",
            Self::Courses => "courses",
            Self::Admin => "admin",
            Self::Profile => "profile",
            Self::Cancel => "cancel",
            Self::Help => "help",
        }
    }

    fn visible_to(&self, role: Option<Role>) -> bool {
        match self {
            Self::Start(_) => role.is_none(),
            Self::Help => true,
            Self::Menu | Self::Profile | Self::Cancel => role.is_some(),
            Self::Tasks | Self::Queue | Self::Archive => matches!(role, Some(Role::Student { .. })),
            Self::Review | Self::Courses => matches!(role, Some(Role::Teacher | Role::Admin)),
            Self::Admin => matches!(role, Some(Role::Admin)),
        }
    }
}

async fn abandon_flow(
    chat: Chat<'_>,
    telegram_user_id: TelegramUserId,
    state: &BotState,
) -> HandlerResult {
    let (bot, chat_id) = (chat.bot(), chat.chat_id());
    if let Some(form) = state.active_form() {
        let menu = chat.menu_keyboard(telegram_user_id).await;
        return teacher::abandon_form(bot, chat_id, form, menu).await;
    }
    let BotState::Flow(flow) = state else {
        return Ok(());
    };
    let Some((text, menu)) = flow.abandon_notice() else {
        return Ok(());
    };
    let keyboard = match menu {
        RestoredMenu::Student => student_keyboard(),
        RestoredMenu::Staff => chat.menu_keyboard(telegram_user_id).await,
        RestoredMenu::Admin => admin_keyboard(),
    };
    bot.send_message(chat_id, text)
        .reply_markup(keyboard)
        .await?;
    Ok(())
}

pub(super) async fn reset_dialogue(dialogue: &BotDialogue) -> HandlerResult {
    match dialogue.exit().await {
        Ok(()) | Err(InMemStorageError::DialogueNotFound) => Ok(()),
    }
}

pub(super) async fn handle_command(
    bot: Bot,
    message: Message,
    command: Command,
    dialogue: BotDialogue,
    state: BotState,
    context: BotContext,
) -> HandlerResult {
    let deps = Deps {
        context: &context,
        dialogue: &dialogue,
    };
    let chat_id = message.chat.id;
    let chat = Chat::new(&bot, chat_id, deps);
    let result = async {
        tracing::Span::current().record("action", command.name());
        if !ensure_private_message(&bot, &message).await? {
            return Ok(());
        }

        let telegram_user_id = message_sender_id(&message)?;

        if let Some(form) = state.active_form()
            && matches!(command, Command::Cancel)
        {
            let Some(screen) = chat.resolve(telegram_user_id).await? else {
                return Ok(());
            };
            if let BotState::Flow(FlowState::ConfirmingTermsExit { form, .. }) = &state {
                return teacher::stay_in_terms(screen, form.clone()).await;
            }
            return teacher::form_back(screen, form).await;
        }
        if !matches!(command, Command::Help | Command::Cancel) {
            reset_dialogue(&dialogue).await?;
            abandon_flow(chat, telegram_user_id, &state).await?;
        }

        if let Some(action) = menu_action_for(&command) {
            return run_menu_action(chat, telegram_user_id, action).await;
        }
        match command {
            Command::Start(payload) => {
                start_registration(chat, telegram_user_id, payload.trim()).await
            }
            Command::Menu => show_home(chat, telegram_user_id).await,
            Command::Cancel => {
                reset_dialogue(&dialogue).await?;
                bot.send_message(chat_id, texts::ACTION_CANCELLED).await?;
                show_home(chat, telegram_user_id).await
            }
            Command::Help => send_help(chat, telegram_user_id).await,
            _ => Ok(()),
        }
    }
    .await;
    finish_handler(&bot, chat_id, result).await
}

fn menu_action_for(command: &Command) -> Option<MenuAction> {
    match command {
        Command::Tasks => Some(MenuAction::Assignments),
        Command::Queue => Some(MenuAction::Queue),
        Command::Archive => Some(MenuAction::Archive),
        Command::Review => Some(MenuAction::Review),
        Command::Courses => Some(MenuAction::Courses),
        Command::Admin => Some(MenuAction::Admin),
        Command::Profile => Some(MenuAction::Profile),
        Command::Start(_) | Command::Menu | Command::Cancel | Command::Help => None,
    }
}

pub(super) async fn handle_message(
    bot: Bot,
    message: Message,
    dialogue: BotDialogue,
    state: BotState,
    context: BotContext,
) -> HandlerResult {
    let chat_id = message.chat.id;
    let result = async {
        tracing::Span::current().record("action", "input");
        if !message.chat.is_private() {
            return Ok(());
        }
        if let Some(shared) = message.shared_users() {
            let telegram_user_id = message_sender_id(&message)?;
            let deps = Deps {
                context: &context,
                dialogue: &dialogue,
            };
            let step = TextStep::new(&bot, &message, telegram_user_id, deps);
            return admin::users_shared(step, shared, &state).await;
        }
        if !matches!(message.kind, MessageKind::Common(_) | MessageKind::Dice(_)) {
            return Ok(());
        }

        if message.text().is_some_and(input::looks_like_command) {
            let text = match state {
                BotState::Flow(_) => texts::UNKNOWN_COMMAND_IN_FLOW,
                BotState::Idle | BotState::Screen(_) => texts::UNKNOWN_COMMAND,
            };
            bot.send_message(chat_id, text).await?;
            return Ok(());
        }

        let telegram_user_id = message_sender_id(&message)?;
        let deps = Deps {
            context: &context,
            dialogue: &dialogue,
        };
        let step = TextStep::new(&bot, &message, telegram_user_id, deps);

        if let Some(action) = message.text().and_then(menu_action) {
            if let Some(ActiveForm::Terms(form)) = state.active_form() {
                let Some(screen) = step.resolve().await? else {
                    return Ok(());
                };
                return teacher::confirm_exit(screen, form.clone(), action, telegram_user_id).await;
            }
            if action == MenuAction::Help {
                return send_help(step.chat(), telegram_user_id).await;
            }
            reset_dialogue(&dialogue).await?;
            abandon_flow(step.chat(), telegram_user_id, &state).await?;
            return run_menu_action(step.chat(), telegram_user_id, action).await;
        }

        match state {
            BotState::Idle => {
                if step.resolve().await?.is_some() {
                    bot.send_message(message.chat.id, texts::USE_THE_MENU)
                        .await?;
                }
            }
            BotState::Screen(ScreenState::Guest) => {
                home::send_guest_hint(&bot, message.chat.id).await?;
            }
            BotState::Flow(FlowState::AwaitingRegistrationName {
                invite,
                group_id,
                courses,
            }) => {
                registration::submit_name(step, invite, group_id, courses).await?;
            }
            BotState::Flow(FlowState::AwaitingSubmission {
                assignment_id,
                makeup,
            }) => {
                student::submit_homework_text(step, assignment_id, makeup).await?;
            }
            BotState::Flow(FlowState::AwaitingReviewScore {
                submission_id,
                max_score,
                late,
                origin,
            }) => {
                review::submit_score_text(step, submission_id, max_score, late, origin).await?;
            }
            BotState::Flow(FlowState::AwaitingReviewComment {
                submission_id,
                decision,
                score,
                return_attempt,
                origin,
            }) => {
                let pending = review::PendingComment {
                    submission_id,
                    decision,
                    score,
                    return_attempt,
                    origin,
                };
                review::submit_comment(step, pending).await?;
            }
            BotState::Flow(FlowState::AwaitingBulkReviewComment { decision, cutoff }) => {
                sandbox::submit_comment(step, decision, cutoff).await?;
            }
            BotState::Flow(FlowState::AwaitingAssignmentFile {
                assignment_id,
                expected_revision,
                creation_flow,
            }) => {
                assignment_files::submit_file(
                    step,
                    assignment_id,
                    expected_revision,
                    creation_flow,
                )
                .await?;
            }
            BotState::Flow(FlowState::AwaitingAssignmentTitle { course_id }) => {
                teacher::submit_title(step, course_id).await?;
            }
            BotState::Flow(FlowState::AwaitingAssignmentBody { course_id, title }) => {
                teacher::submit_body(step, course_id, title).await?;
            }
            BotState::Flow(FlowState::AwaitingAssignmentMaxAttempts {
                message_id,
                text,
                groups,
            }) => {
                teacher::submit_max_attempts(step, message_id, text, groups).await?;
            }
            BotState::Flow(FlowState::ChoosingGrading { message_id, draft }) => {
                teacher::submit_max_score(step, Some(message_id), draft).await?;
            }
            BotState::Flow(FlowState::AwaitingMaxScore { draft }) => {
                teacher::submit_max_score(step, None, draft).await?;
            }
            BotState::Flow(FlowState::ConfiguringTerms(form)) => {
                teacher::submit_terms(step, form).await?;
            }
            BotState::Flow(FlowState::ConfiguringMakeup(form)) => {
                teacher::submit_makeup_text(step, form).await?;
            }
            BotState::Flow(FlowState::AwaitingAttemptAmount {
                message_id,
                assignment_id,
                student_id,
            }) => {
                teacher::submit_attempt_amount(step, message_id, assignment_id, student_id).await?;
            }
            BotState::Flow(FlowState::Admin(flow)) => admin::submit_text(step, flow).await?,
            state => {
                if let Some(hint) = state.button_hint() {
                    bot.send_message(chat_id, hint).await?;
                }
            }
        }

        Ok(())
    }
    .await;
    finish_handler(&bot, chat_id, result).await
}

async fn run_menu_action(
    chat: Chat<'_>,
    telegram_user_id: TelegramUserId,
    action: MenuAction,
) -> HandlerResult {
    tracing::Span::current().record("action", tracing::field::debug(action));
    let Some(target) = menu_target(action) else {
        return send_help(chat, telegram_user_id).await;
    };
    replay(chat, telegram_user_id, target, Shown::at(chat.now())).await
}

#[derive(Clone, Copy, Default)]
struct Shown<'a> {
    at: Option<DateTime<Utc>>,
    text: Option<&'a str>,
}

impl<'a> Shown<'a> {
    fn at(at: DateTime<Utc>) -> Self {
        Self {
            at: Some(at),
            text: None,
        }
    }

    fn of(message: &'a Message) -> Self {
        Self {
            at: Some(message.date),
            text: message.text(),
        }
    }
}

async fn replay(
    chat: Chat<'_>,
    telegram_user_id: TelegramUserId,
    action: ReplayableAction,
    shown: Shown<'_>,
) -> HandlerResult {
    let Some(screen) = chat.resolve(telegram_user_id).await? else {
        return Ok(());
    };
    handle_replayable_action(screen, action, shown).await
}

fn menu_target(action: MenuAction) -> Option<ReplayableAction> {
    Some(match action {
        MenuAction::Assignments => ReplayableAction::Page(PageTarget::Assignments, 0),
        MenuAction::Archive => ReplayableAction::Page(PageTarget::Archive, 0),
        MenuAction::Queue => ReplayableAction::Page(PageTarget::QueuePlaces, 0),
        MenuAction::Review => ReplayableAction::ReviewHub,
        MenuAction::Courses => ReplayableAction::Page(PageTarget::Courses, 0),
        MenuAction::Sandbox => ReplayableAction::Page(PageTarget::Sandbox, 0),
        MenuAction::Admin => ReplayableAction::Admin(AdminNav::Home),
        MenuAction::Profile => ReplayableAction::Profile,
        MenuAction::Help => return None,
    })
}

pub(super) async fn handle_callback(
    bot: Bot,
    query: CallbackQuery,
    dialogue: BotDialogue,
    state: BotState,
    context: BotContext,
) -> HandlerResult {
    let action = query.data.as_deref().and_then(callbacks::parse);
    if let Some(action) = action {
        tracing::Span::current().record("action", tracing::field::debug(action));
    }
    if let Err(error) = bot
        .answer_callback_query(query.id.clone())
        .cache_time(0)
        .await
    {
        if is_invalid_token(&error) {
            return Err(error.into());
        }
        tracing::warn!(
            kind = "callback_ack_failed",
            "Telegram callback acknowledgement failed"
        );
    }

    let Some(origin) = query.message.as_ref() else {
        return Ok(());
    };
    if !origin.chat().is_private() {
        return Ok(());
    }
    let chat_id = origin.chat().id;
    let message_id = origin.id();
    let shown = query.regular_message().map(Shown::of).unwrap_or_default();
    let result = async {
        let telegram_user_id = sender_id(&query.from)?;
        if query.data.is_none() {
            return Ok(());
        }
        let Some(action) = action else {
            send_stale_button(&bot, chat_id).await?;
            return Ok(());
        };
        if action == CallbackAction::Noop {
            return Ok(());
        }
        let deps = Deps {
            context: &context,
            dialogue: &dialogue,
        };
        let chat = Chat::new(&bot, chat_id, deps);
        if let CallbackAction::Replayable(replayable) = action {
            reset_dialogue(&dialogue).await?;
            if state.is_restarted_by(replayable) {
                let restarted = replay(chat, telegram_user_id, replayable, shown).await;
                if let Err(BotError::App(_)) = restarted {
                    abandon_flow(chat, telegram_user_id, &state).await?;
                }
                return restarted;
            }
            abandon_flow(chat, telegram_user_id, &state).await?;
        }
        match action {
            CallbackAction::Flow(FlowAction::RegistrationGroup(group_id)) => {
                return registration::choose_group(chat, message_id, group_id, &state).await;
            }
            CallbackAction::Flow(FlowAction::RegistrationSubject(course_id)) => {
                return registration::toggle_registration_subject(
                    chat, message_id, course_id, state,
                )
                .await;
            }
            CallbackAction::Flow(FlowAction::RegistrationSubjectsDone) => {
                return registration::finish_registration_subjects(chat, message_id, state).await;
            }
            _ => {}
        }
        let Some(screen) = chat.resolve(telegram_user_id).await? else {
            return Ok(());
        };

        match action {
            CallbackAction::Replayable(action) => {
                handle_replayable_action(screen, action, shown).await
            }
            CallbackAction::Screen(action) => {
                handle_screen_action(screen, message_id, action, state).await
            }
            CallbackAction::Flow(action) => {
                handle_flow_action(screen, telegram_user_id, message_id, action, state).await
            }
            CallbackAction::Informational(InformationalAction::StudentContact {
                course_id,
                student_id,
            }) => contact::show(screen, message_id, course_id, student_id).await,
            CallbackAction::Informational(InformationalAction::GradeSheet { course_id }) => {
                teacher::send_grade_sheet(screen, course_id).await
            }
            CallbackAction::Informational(InformationalAction::OpenStudentWork {
                assignment_id,
                student_id,
            }) => teacher::open_student_work(screen, assignment_id, student_id).await,
            CallbackAction::Informational(InformationalAction::StudentWorkPage {
                assignment_id,
                student_id,
                page,
            }) => {
                teacher::student_work_page(screen, message_id, assignment_id, student_id, page)
                    .await
            }
            CallbackAction::Informational(InformationalAction::Attempt(submission_id)) => {
                teacher::send_attempt_text(screen, message_id, submission_id).await
            }
            CallbackAction::Noop => Ok(()),
        }
    }
    .await;
    finish_handler(&bot, chat_id, result).await
}

async fn handle_replayable_action(
    screen: ActorChat<'_>,
    action: ReplayableAction,
    shown: Shown<'_>,
) -> HandlerResult {
    match action {
        ReplayableAction::Page(target, number) => {
            let page = PageRequest::new(number);
            match target {
                PageTarget::Assignments => student::show_assignments_page(screen, page).await,
                PageTarget::Archive => student::show_archive_page(screen, page).await,
                PageTarget::QueuePlaces => student::show_queue_page(screen, page).await,
                PageTarget::Courses => teacher::show_courses_page(screen, page).await,
                PageTarget::ClosedCourses => teacher::show_closed_courses_page(screen, page).await,
                PageTarget::Sandbox => sandbox::show_page(screen, page).await,
                PageTarget::ReviewList => review::show_list(screen, page).await,
                PageTarget::Course(id) => {
                    teacher::show_course_assignments_page(screen, id, page).await
                }
                PageTarget::Students(id) => teacher::show_students_page(screen, id, page).await,
                PageTarget::Gradebook(course, group) => {
                    teacher::show_gradebook_page(screen, course, group, page).await
                }
                PageTarget::History(id) => student::show_history(screen, id, page).await,
                PageTarget::StudentGrades(course, student) => {
                    teacher::show_student_grades_page(screen, course, student, page, None).await
                }
                PageTarget::StudentAssignments(course, student) => {
                    teacher::show_student_assignments_page(screen, course, student, page).await
                }
                PageTarget::Roster(course) => {
                    let page = PageRequest::sized(number, ROSTER_PAGE_SIZE);
                    teacher::show_roster_page(screen, course, page).await
                }
            }
        }
        ReplayableAction::Profile => show_profile(screen).await,
        ReplayableAction::ReviewHub => review::show_hub(screen).await,
        ReplayableAction::NextReview(subject) => {
            review::show_next(screen, review::Queue::Main(subject)).await
        }
        ReplayableAction::NextMakeupReview => {
            review::show_next(screen, review::Queue::Makeup).await
        }
        ReplayableAction::CourseMakeup(course_id) => {
            teacher::ensure_course_open(screen, course_id).await?;
            teacher::open_makeup(screen, course_id).await
        }
        ReplayableAction::Assignment(assignment_id) => {
            student::show_assignment(screen, assignment_id).await
        }
        ReplayableAction::ManageAssignment(assignment_id) => {
            teacher::show_assignment(screen, assignment_id).await
        }
        ReplayableAction::StartAssignmentCreation(course_id) => {
            teacher::ensure_course_open(screen, course_id).await?;
            screen
                .dialogue()
                .update(BotState::Flow(FlowState::AwaitingAssignmentTitle {
                    course_id,
                }))
                .await?;
            screen.ask(texts::ASSIGNMENT_TITLE_PROMPT).await
        }
        ReplayableAction::StartSubmission(assignment_id, button) => {
            let (button, shown_at) = match shown.at {
                Some(at) => (button, at),
                None => (SubmissionKind::Regular, screen.now()),
            };
            student::start_submission(screen, assignment_id, button, shown_at).await
        }
        ReplayableAction::AssignmentFiles(assignment_id) => {
            assignment_files::show(screen, assignment_id, false).await
        }
        ReplayableAction::CourseInvite(course_id) => {
            teacher::show_course_invite(screen, course_id).await
        }
        ReplayableAction::Gradebook(course_id) => teacher::show_gradebook(screen, course_id).await,
        ReplayableAction::OpenSandboxReview(submission_id) => {
            review::open(screen, submission_id, ReviewOrigin::Sandbox).await
        }
        ReplayableAction::StartWithdrawal(submission_id) => {
            student::withdrawal_step(screen, submission_id, None).await
        }
        ReplayableAction::ConfirmWithdrawal(submission_id) => {
            student::withdrawal_step(screen, submission_id, shown.text).await
        }
        ReplayableAction::PickReview(submission_id) => {
            review::open(screen, submission_id, ReviewOrigin::List).await
        }
        ReplayableAction::ReviewFromHistory(submission_id) => {
            review::open(screen, submission_id, ReviewOrigin::History).await
        }
        ReplayableAction::GrantAttempts(assignment_id, student_id) => {
            teacher::ask_attempt_amount(screen, assignment_id, student_id).await
        }
        ReplayableAction::Admin(nav) => admin::open(screen, nav).await,
    }
}

async fn handle_screen_action(
    screen: ActorChat<'_>,
    message_id: MessageId,
    action: ScreenAction,
    state: BotState,
) -> HandlerResult {
    match action {
        ScreenAction::AddFile => assignment_files::ask_upload(screen, message_id, &state).await,
        ScreenAction::OpenFile(index) => {
            assignment_files::open(screen, message_id, &state, index).await
        }
        ScreenAction::DeleteFile(index) => {
            assignment_files::request_deletion(screen, message_id, &state, index).await
        }
        ScreenAction::FinishFileCreation => {
            let Some(files) = state
                .files_screen(message_id)
                .filter(|files| files.creation_flow)
            else {
                return screen.stale().await;
            };
            teacher::show_assignment(screen, files.assignment_id).await
        }
        ScreenAction::Publish(id) => {
            teacher::publish_assignment(screen, message_id, id, &state).await
        }
        ScreenAction::Archive(id) => {
            teacher::archive_assignment(screen, message_id, id, &state).await
        }
        ScreenAction::ChangeDeadline(id) => {
            teacher::begin_terms_edit(screen, message_id, id, &state).await
        }
        ScreenAction::RotateCourseInvite => {
            teacher::ask_invite_rotation(screen, message_id, &state).await
        }
        ScreenAction::BulkReview(decision) => {
            sandbox::ask_comment(screen, message_id, decision, &state).await
        }
        ScreenAction::GrantMakeupAttempt => {
            review::grant_makeup_attempt(screen, message_id, &state).await
        }
        ScreenAction::Admin(action) => {
            admin::handle_screen(screen, message_id, action, &state).await
        }
    }
}

async fn handle_flow_action(
    screen: ActorChat<'_>,
    telegram_user_id: TelegramUserId,
    message_id: MessageId,
    action: FlowAction,
    state: BotState,
) -> HandlerResult {
    match action {
        FlowAction::ConfirmFileDeletion => {
            assignment_files::confirm_deletion(screen, message_id, &state).await?;
        }
        FlowAction::CancelFileDeletion => {
            assignment_files::cancel_deletion(screen, message_id, &state).await?;
        }
        FlowAction::Review {
            decision,
            submission_id,
        } => {
            review::handle_decision(screen, telegram_user_id, submission_id, decision, state)
                .await?;
        }
        FlowAction::ChangeReviewDecision(submission_id) => {
            review::change_decision(screen, telegram_user_id, submission_id, &state).await?;
        }
        FlowAction::ReturnForRework(submission_id) => {
            review::handle_rework(screen, submission_id, &state).await?;
        }
        FlowAction::Grading(choice) => {
            teacher::handle_grading(screen, message_id, choice, state).await?;
        }
        FlowAction::LatePolicy(choice) => {
            teacher::handle_late_policy(screen, message_id, choice, state).await?;
        }
        FlowAction::Penalty(choice) => {
            teacher::handle_terms_amount(screen, message_id, choice, state, TermsStep::Penalty)
                .await?
        }
        FlowAction::Periods(choice) => {
            teacher::handle_terms_amount(screen, message_id, choice, state, TermsStep::Periods)
                .await?
        }
        FlowAction::DurationPeriods(periods) => {
            teacher::handle_duration_periods(screen, message_id, periods, state).await?
        }
        FlowAction::PenaltyPeriod => teacher::handle_period(screen, message_id, state).await?,
        FlowAction::PeriodDays(choice) => {
            teacher::handle_terms_amount(screen, message_id, choice, state, TermsStep::Period)
                .await?
        }
        FlowAction::Terms(action) => {
            teacher::handle_terms(screen, message_id, action, state).await?
        }
        FlowAction::ReviewScore {
            submission_id,
            choice,
        } => {
            review::handle_review_score(screen, submission_id, choice, state).await?;
        }
        FlowAction::MaxAttempts(choice) => {
            teacher::handle_max_attempts(screen, message_id, choice, state).await?;
        }
        FlowAction::Deadline(action) => {
            teacher::handle_deadline(screen, message_id, action, state).await?;
        }
        FlowAction::SelectStudent(student_id) => {
            teacher::select_student(screen, message_id, student_id, state).await?;
        }
        FlowAction::ExtraAttempts(choice) => {
            teacher::handle_extra_attempts(screen, message_id, choice, state).await?;
        }
        FlowAction::ConfirmInviteRotation => {
            teacher::confirm_invite_rotation(screen, message_id, &state).await?;
        }
        FlowAction::CancelInviteRotation => {
            teacher::cancel_invite_rotation(screen, message_id, &state).await?;
        }
        FlowAction::RegistrationGroup(group_id) => {
            registration::choose_group(screen.chat(), message_id, group_id, &state).await?;
        }
        FlowAction::RegistrationSubject(course_id) => {
            registration::toggle_registration_subject(screen.chat(), message_id, course_id, state)
                .await?;
        }
        FlowAction::RegistrationSubjectsDone => {
            registration::finish_registration_subjects(screen.chat(), message_id, state).await?;
        }
        FlowAction::EnrollSubject(course_id) => {
            registration::toggle_enrollment_subject(screen, message_id, course_id, state).await?;
        }
        FlowAction::EnrollSubjectsDone => {
            registration::finish_enrollment(screen, message_id, state).await?;
        }
        FlowAction::AssignmentGroup(group_id) => {
            teacher::toggle_assignment_group(screen, message_id, group_id, state).await?;
        }
        FlowAction::AssignmentGroupsDone => {
            teacher::finish_assignment_groups(screen, message_id, state).await?;
        }
        FlowAction::MakeupAnswer(choice) => {
            if state.active_makeup().is_some() {
                teacher::handle_makeup_answer(screen, message_id, choice, state).await?;
            } else {
                teacher::handle_makeup(screen, message_id, choice, state).await?;
            }
        }
        FlowAction::MakeupAttempts(choice) => {
            teacher::handle_makeup_attempts(screen, message_id, choice, state).await?;
        }
        FlowAction::MakeupForm(action) => {
            teacher::handle_makeup_form(screen, message_id, action, state).await?;
        }
        FlowAction::Admin(step) => admin::handle_step(screen, message_id, step, state).await?,
    }

    Ok(())
}

async fn ensure_private_message(bot: &Bot, message: &Message) -> HandlerResult<bool> {
    if message.chat.is_private() {
        return Ok(true);
    }

    bot.send_message(message.chat.id, texts::PRIVATE_CHATS_ONLY)
        .await?;
    Ok(false)
}

fn message_sender_id(message: &Message) -> HandlerResult<TelegramUserId> {
    sender_id(
        message
            .from
            .as_ref()
            .context("private Telegram message has no sender")?,
    )
}

fn sender_id(user: &User) -> HandlerResult<TelegramUserId> {
    let value = i64::try_from(user.id.0).context("Telegram user id does not fit into i64")?;
    TelegramUserId::new(value).map_err(|error| anyhow!(error).into())
}

#[cfg(test)]
mod tests {
    use chrono::Utc;

    use super::*;
    use crate::bot::callbacks::AmountChoice;
    use crate::bot::views::{
        ReviewButtons, ReviewedWork, assignment_actions_keyboard, attempts_keyboard,
        review_keyboard, student_menu, teacher_menu,
    };
    use crate::domain::{AssignmentId, SubmissionId, TeachingCourseId, UserId};

    #[test]
    fn command_names_match_the_declared_bot_commands() {
        for declared in Command::bot_commands() {
            let parsed = Command::parse(&declared.command, "test_bot").unwrap();

            assert_eq!(declared.command.trim_start_matches('/'), parsed.name());
        }
    }

    #[test]
    fn cancel_command_remains_part_of_the_telegram_contract() {
        assert!(matches!(
            Command::parse("/cancel", "test_bot").unwrap(),
            Command::Cancel
        ));
    }

    #[test]
    fn start_keeps_its_payload_as_sent() {
        for (input, expected) in [
            ("/start", ""),
            ("/start abc_DEF-1", "abc_DEF-1"),
            ("/start  two words ", " two words "),
        ] {
            let Command::Start(payload) = Command::parse(input, "test_bot").unwrap() else {
                panic!("{input} is the start command");
            };

            assert_eq!(payload, expected, "{input}");
        }
    }

    #[test]
    fn every_menu_screen_is_reachable_by_a_command() {
        for (input, expected) in [
            ("/tasks", MenuAction::Assignments),
            ("/queue", MenuAction::Queue),
            ("/archive", MenuAction::Archive),
            ("/review", MenuAction::Review),
            ("/courses", MenuAction::Courses),
            ("/profile", MenuAction::Profile),
        ] {
            let action = menu_action_for(&Command::parse(input, "test_bot").unwrap());
            assert_eq!(action, Some(expected), "{input}");
        }
    }

    #[test]
    fn legacy_menu_buttons_commands_and_first_pages_share_a_route() {
        for (command, legacy, target) in [
            (
                "/tasks",
                callbacks::MENU_ASSIGNMENTS,
                PageTarget::Assignments,
            ),
            ("/archive", callbacks::MENU_ARCHIVE, PageTarget::Archive),
            ("/queue", callbacks::MENU_QUEUE, PageTarget::QueuePlaces),
            ("/courses", callbacks::MENU_COURSES, PageTarget::Courses),
        ] {
            let menu = menu_action_for(&Command::parse(command, "test_bot").unwrap()).unwrap();
            let expected = menu_target(menu).map(CallbackAction::Replayable);
            assert_eq!(callbacks::parse(legacy), expected, "{legacy}");
            assert_eq!(callbacks::parse(&target.callback(0)), expected, "{command}");
            assert_eq!(menu_target(menu).unwrap().callback(), legacy);
        }
    }

    fn admin_section_keyboards() -> Vec<teloxide::types::InlineKeyboardMarkup> {
        use std::collections::BTreeSet;

        use crate::app::{
            AdminCourseCard, OfferedCourse, StoredSubject, StudentCard, StudentEnrollment,
            StudentListItem, TeachingCourseDetails,
        };
        use crate::bot::views::{
            admin_add_group_keyboard, admin_close_keyboard, admin_course_groups_keyboard,
            admin_course_keyboard, admin_course_subjects_keyboard, admin_course_teachers_keyboard,
            admin_courses_keyboard, admin_group_keyboard, admin_groups_keyboard,
            admin_home_keyboard, admin_keep_name_keyboard, admin_levels_keyboard,
            admin_search_keyboard, admin_student_courses_keyboard, admin_student_groups_keyboard,
            admin_student_keyboard, admin_subject_keyboard, admin_subjects_keyboard,
            admin_teacher_courses_keyboard, admin_teacher_keyboard, admin_teachers_keyboard,
            admin_unenroll_keyboard, admin_years_keyboard, closed_courses_row,
        };
        use crate::domain::EducationLevel;
        use crate::pagination::Page;
        use crate::test_support::{
            closed_course, student, student_group, subject, teacher, teaching_course,
        };

        fn paged<T>(items: Vec<T>) -> Page<T> {
            Page {
                items,
                page: 1,
                next_page: Some(2),
            }
        }

        let teacher = teacher(1);
        let group = student_group("group");
        let other = student_group("other");
        let learner = student(2, &group);
        let subject = subject("Предмет");
        let open = teaching_course(&subject, &[&group], &teacher);
        let closed = closed_course(&open);
        let details = |course: &crate::domain::TeachingCourse| TeachingCourseDetails {
            course: course.clone(),
            subject: subject.clone(),
            groups: vec![group.clone()],
        };
        let card =
            |course: &crate::domain::TeachingCourse, sandbox, actor_teaches| AdminCourseCard {
                details: details(course),
                sandbox,
                teachers: vec![teacher.clone()],
                actor_teaches,
            };
        let student_card = StudentCard {
            student: learner.clone(),
            group: group.clone(),
            enrollments: vec![StudentEnrollment {
                course_id: open.id(),
                subject_name: "Предмет".to_owned(),
                blocking_submissions: 0,
            }],
            blocking_submissions: 0,
        };
        let found = paged(vec![StudentListItem {
            student_id: learner.id(),
            display_name: "Студент".to_owned(),
            group_code: "group".to_owned(),
        }]);
        let offered = [OfferedCourse {
            course_id: open.id(),
            subject: subject.clone(),
        }];
        let stored = paged(vec![StoredSubject {
            subject: subject.clone(),
            sandbox: false,
        }]);
        let groups = paged(vec![group.clone(), other.clone()]);
        let staff = paged(vec![teacher.clone()]);
        let courses = paged(vec![details(&open), details(&closed)]);

        vec![
            admin_home_keyboard(),
            admin_search_keyboard(&found),
            admin_student_keyboard(&student_card),
            admin_student_groups_keyboard(learner.id(), &groups, group.id()),
            admin_student_courses_keyboard(&offered, &BTreeSet::from([open.id()])),
            admin_unenroll_keyboard(learner.id()),
            admin_teachers_keyboard(&staff),
            admin_teacher_keyboard(teacher.id()),
            admin_keep_name_keyboard("Имя"),
            admin_teacher_courses_keyboard(teacher.id(), &courses),
            admin_groups_keyboard(&groups),
            admin_group_keyboard(group.id()),
            admin_levels_keyboard(),
            admin_years_keyboard(EducationLevel::Specialist, AdminNav::Group(group.id())),
            admin_subjects_keyboard(&stored),
            admin_subject_keyboard(subject.id()),
            admin_courses_keyboard(&courses, false),
            admin_courses_keyboard(&courses, true),
            admin_course_keyboard(&card(&open, false, false)),
            admin_course_keyboard(&card(&open, true, true)),
            admin_course_keyboard(&card(&closed, false, false)),
            admin_course_subjects_keyboard(&stored),
            admin_course_groups_keyboard(&groups, &BTreeSet::from([group.id()])),
            admin_course_teachers_keyboard(&staff, &BTreeSet::from([teacher.id()])),
            admin_add_group_keyboard(open.id(), &groups),
            admin_close_keyboard(open.id()),
            teloxide::types::InlineKeyboardMarkup::new([closed_courses_row()]),
        ]
    }

    #[test]
    fn every_button_the_bot_sends_is_routable() {
        use crate::app::{
            AssignmentStudentSummary, CourseStudent, MakeupQuestion, StudentAssignment,
            StudentAssignmentState, StudentWork, StudentWorkRow, TeachingCourseDetails,
            UndecidedAssignment,
        };
        use crate::bot::assignment_form::{AssignmentTerms, TermsForm, TermsStep};
        use crate::bot::callbacks::MakeupFormAction;
        use crate::bot::makeup_form::{MakeupForm, MakeupStep};
        use crate::bot::views::{
            AssignmentAction, AssignmentFilesButtons, MakeupFollowupButtons,
            assignment_files_keyboard, assignment_groups_keyboard, assignment_students_keyboard,
            attempts_keyboard, calendar_keyboard, confirm_file_deletion_keyboard,
            confirm_invite_rotation_keyboard, contact_keyboard, course_assignments_keyboard,
            course_invite_keyboard, courses_keyboard, deadline_options_keyboard,
            gradebook_groups_keyboard, gradebook_students_keyboard, grading_keyboard,
            late_policy_keyboard, list_followup_keyboard, makeup_answer_keyboard,
            makeup_attempts_keyboard, makeup_followup_keyboard, makeup_form_view,
            paginated_keyboard, penalty_keyboard, queue_followup_keyboard,
            registration_groups_keyboard, reopen_assignment_keyboard, review_decision_keyboard,
            review_hub_keyboard, review_list_keyboard, review_score_keyboard, roster_keyboard,
            sandbox_keyboard, student_assignment_keyboard, student_assignments_keyboard,
            student_grades_keyboard, student_keyboard, student_work_assignments_keyboard,
            student_work_keyboard, subjects_keyboard, submission_history_keyboard,
            teacher_keyboard, terms_exit_keyboard, terms_form_view, terms_keyboard,
            withdrawal_confirmation_keyboard, withdrawal_hint_keyboard,
        };
        use crate::domain::{
            CourseMakeup, DeductedFrom, FilePresentation, Grading, StoredFileId,
            StoredFileMetadata, StoredFileOwner, StoredFileParts, SubmissionKind, SubmissionStatus,
        };
        use crate::pagination::Page;
        use crate::test_support::{
            assignment, course_for, history, student, student_group, subject, teacher,
            teaching_course, vladivostok,
        };

        let teacher = teacher(1);
        let group = student_group("test-group");
        let other_group = student_group("other-group");
        let course = course_for(&group, &teacher);
        let stream = TeachingCourseDetails {
            course: teaching_course(&subject("Stream"), &[&group, &other_group], &teacher),
            subject: subject("Stream"),
            groups: vec![group.clone(), other_group.clone()],
        };
        let draft = assignment(&course, &teacher).build();
        let assignment = assignment(&course, &teacher).scored(5).published().build();
        let mut archived = assignment.clone();
        archived.archive(&course, &teacher).unwrap();
        let single = TeachingCourseDetails {
            course: course.clone(),
            subject: subject("Single"),
            groups: vec![group.clone()],
        };
        let student_assignment = StudentAssignment {
            assignment: assignment.clone(),
            subject: subject("Single"),
            history: history().build(),
            makeup_pool: None,
        };
        let offered_course = crate::app::OfferedCourse {
            course_id: course.id(),
            subject: subject("Single"),
        };
        let course_student = CourseStudent {
            student_id: UserId::new(),
            display_name: "Student".to_owned(),
        };
        let assignment_student = AssignmentStudentSummary {
            student: student(2, &group),
            group_code: "test-group".to_owned(),
            history: history().build(),
        };
        let file = StoredFileMetadata::restore(StoredFileParts {
            id: StoredFileId::new(),
            owner: StoredFileOwner::Assignment(assignment.id()),
            position: 1,
            presentation: FilePresentation::Document,
            filename: "file.txt".to_owned(),
            mime_type: Some("text/plain".to_owned()),
            size_bytes: 4,
            sha256: [0; 32],
            created_at: Utc::now(),
        })
        .unwrap();
        let today = chrono::NaiveDate::from_ymd_opt(2026, 8, 13).unwrap();
        let timezone = vladivostok();
        let student_id = UserId::new();
        let contact = InformationalAction::StudentContact {
            course_id: course.id(),
            student_id,
        };
        let reviewed_work = || ReviewedWork {
            submission_id: SubmissionId::new(),
            course_id: course.id(),
            assignment_id: assignment.id(),
            student_id,
        };
        let work_row = |status| StudentWorkRow {
            submission_id: SubmissionId::new(),
            attempt_number: 1,
            kind: SubmissionKind::Regular,
            status,
            submitted_at: Utc::now(),
            withdrawn_at: None,
            grade: None,
            reviewer_name: None,
            review_comment: None,
            counted: false,
        };
        let work = |page, next_page, pending| StudentWork {
            assignment: assignment.clone(),
            subject: subject("Single"),
            student: student(2, &group),
            group_code: "test-group".to_owned(),
            history: history().used(2).build(),
            makeup_pool: None,
            pending,
            submissions: Page {
                items: vec![
                    work_row(SubmissionStatus::PendingReview),
                    work_row(SubmissionStatus::Withdrawn),
                    work_row(SubmissionStatus::Rejected),
                ],
                page,
                next_page,
            },
        };

        let terms = AssignmentTerms {
            deducted_from: Some(DeductedFrom::CourseTotal),
            penalty_per_period: Some(1),
            max_periods: Some(4),
            ..AssignmentTerms::editing(
                &assignment,
                0,
                MakeupQuestion {
                    enabled: true,
                    hint: Some(3),
                },
            )
        };
        let sandbox_submission = crate::app::PendingSubmission {
            submission_id: SubmissionId::new(),
            kind: crate::domain::SubmissionKind::Makeup,
            subject_name: "Backend".to_owned(),
            assignment_title: "Trial".to_owned(),
            student_name: "Student".to_owned(),
            submitted_at: Utc::now(),
        };

        let subject_queues = [
            crate::app::SubjectQueue {
                subject_id: crate::domain::SubjectId::new(),
                subject_name: "Backend".to_owned(),
                pending: 12,
            },
            crate::app::SubjectQueue {
                subject_id: crate::domain::SubjectId::new(),
                subject_name: "Frontend".to_owned(),
                pending: 5,
            },
        ];

        let mut keyboards = vec![
            student_menu(),
            teacher_menu(Some(1)),
            student_assignments_keyboard(
                std::slice::from_ref(&student_assignment),
                PageTarget::Assignments,
                1,
                Some(2),
            ),
            student_assignment_keyboard(
                &assignment,
                true,
                Some(AssignmentAction::Submit(SubmissionKind::Regular)),
            ),
            student_assignment_keyboard(
                &assignment,
                false,
                Some(AssignmentAction::Submit(SubmissionKind::Makeup)),
            ),
            student_assignment_keyboard(
                &assignment,
                true,
                Some(AssignmentAction::Withdraw(SubmissionId::new())),
            ),
            student_assignment_keyboard(&archived, false, None),
            withdrawal_hint_keyboard(SubmissionId::new()),
            withdrawal_confirmation_keyboard(SubmissionId::new(), assignment.id()),
            reopen_assignment_keyboard(assignment.id()),
            submission_history_keyboard(assignment.id(), 1, Some(2)),
            courses_keyboard(&[single, stream.clone()]),
            review_keyboard(
                reviewed_work(),
                ReviewButtons {
                    accept: Some(texts::BUTTON_ACCEPT.to_owned()),
                    rework: true,
                    submissions: 3,
                },
            ),
            review_keyboard(
                reviewed_work(),
                ReviewButtons {
                    accept: None,
                    rework: false,
                    submissions: 1,
                },
            ),
            student_work_keyboard(&work(0, Some(1), Some(SubmissionId::new()))),
            student_work_keyboard(&work(3, None, None)),
            student_work_keyboard(&StudentWork {
                submissions: Page {
                    items: Vec::new(),
                    page: 4,
                    next_page: None,
                },
                ..work(0, None, None)
            }),
            student_work_assignments_keyboard(
                course.id(),
                student_id,
                &[StudentAssignmentState {
                    assignment: assignment.clone(),
                    history: history().build(),
                }],
            ),
            review_decision_keyboard(SubmissionId::new()),
            review_hub_keyboard(17, &subject_queues, 5),
            queue_followup_keyboard(Some(subject_queues[0].subject_id), Some(12)),
            queue_followup_keyboard(None, Some(0)),
            list_followup_keyboard(),
            review_list_keyboard(std::slice::from_ref(&sandbox_submission), 1, Some(2)),
            makeup_followup_keyboard(MakeupFollowupButtons {
                next_makeup: true,
                grant_attempt: true,
            }),
            student_grades_keyboard(course.id(), group.id(), student_id, true),
            contact_keyboard(
                contact,
                Some("https://t.me/student_name".parse().unwrap()),
                texts::BUTTON_REFRESH_CONTACT,
            ),
            contact_keyboard(
                contact,
                Some("tg://user?id=12345".parse().unwrap()),
                texts::BUTTON_REFRESH_CONTACT,
            ),
            contact_keyboard(contact, None, texts::BUTTON_REFRESH_CONTACT),
            contact_keyboard(contact, None, texts::BUTTON_RETRY_CONTACT),
            course_assignments_keyboard(
                course.id(),
                std::slice::from_ref(&assignment),
                None,
                &timezone,
                false,
            ),
            course_assignments_keyboard(
                course.id(),
                std::slice::from_ref(&assignment),
                None,
                &timezone,
                true,
            ),
            course_assignments_keyboard(
                course.id(),
                &[],
                Some(
                    CourseMakeup::open(
                        crate::test_support::t0() + chrono::Duration::days(30),
                        3,
                        crate::test_support::t0(),
                    )
                    .unwrap(),
                ),
                &timezone,
                false,
            ),
            makeup_attempts_keyboard(),
            makeup_answer_keyboard(Grading::scored(10).unwrap(), Some(6)),
            makeup_answer_keyboard(Grading::scored(20).unwrap(), Some(12)),
            makeup_answer_keyboard(Grading::PassFail, None),
            assignment_actions_keyboard(&draft, false),
            assignment_actions_keyboard(&assignment, false),
            assignment_actions_keyboard(&archived, false),
            assignment_actions_keyboard(&draft, true),
            assignment_actions_keyboard(&archived, true),
            attempts_keyboard(FlowAction::MaxAttempts),
            attempts_keyboard(FlowAction::ExtraAttempts),
            grading_keyboard(),
            late_policy_keyboard(),
            penalty_keyboard(7),
            terms_keyboard(&terms, &terms.complete().unwrap(), &timezone),
            terms_exit_keyboard(),
            review_score_keyboard(SubmissionId::new(), 10),
            deadline_options_keyboard(&timezone, crate::test_support::t0()),
            calendar_keyboard(today, today),
            assignment_files_keyboard(
                &assignment,
                &[file],
                AssignmentFilesButtons {
                    add: true,
                    creation_flow: true,
                },
            ),
            assignment_files_keyboard(
                &assignment,
                &[],
                AssignmentFilesButtons {
                    add: true,
                    creation_flow: false,
                },
            ),
            confirm_file_deletion_keyboard(),
            assignment_students_keyboard(assignment.id(), &[assignment_student], true),
            gradebook_students_keyboard(course.id(), &[course_student]),
            gradebook_groups_keyboard(stream.course.id(), &stream.groups),
            registration_groups_keyboard(&stream.groups),
            subjects_keyboard(
                std::slice::from_ref(&offered_course),
                &std::collections::BTreeSet::from([course.id()]),
                FlowAction::RegistrationSubject,
                FlowAction::RegistrationSubjectsDone,
            ),
            subjects_keyboard(
                std::slice::from_ref(&offered_course),
                &std::collections::BTreeSet::new(),
                FlowAction::EnrollSubject,
                FlowAction::EnrollSubjectsDone,
            ),
            assignment_groups_keyboard(
                &stream.groups,
                &std::collections::BTreeSet::from([group.id()]),
            ),
            course_invite_keyboard(course.id()),
            confirm_invite_rotation_keyboard(),
            sandbox_keyboard(std::slice::from_ref(&sandbox_submission), 1, Some(2)),
            paginated_keyboard(
                roster_keyboard(course.id(), false),
                PageTarget::Roster(course.id()),
                1,
                Some(2),
            ),
            roster_keyboard(course.id(), true),
        ];

        let opened = CourseMakeup::open(
            crate::test_support::t0() + chrono::Duration::days(30),
            3,
            crate::test_support::t0(),
        )
        .unwrap();
        let undecided = vec![UndecidedAssignment {
            assignment_id: assignment.id(),
            title: "Lab".to_owned(),
            grading: assignment.grading(),
        }];
        let mut forms = vec![MakeupForm::new(
            course.id(),
            None,
            undecided.clone(),
            crate::test_support::t0(),
        )];
        for step in [MakeupStep::Attempts, MakeupStep::Scale(0)] {
            let mut form = MakeupForm::new(
                course.id(),
                None,
                undecided.clone(),
                crate::test_support::t0(),
            );
            form.go(step);
            forms.push(form);
        }
        let mut summary = MakeupForm::new(
            course.id(),
            Some(opened),
            Vec::new(),
            crate::test_support::t0(),
        );
        forms.push(summary.clone());
        assert!(summary.edit(MakeupFormAction::Disable));
        forms.push(summary);
        let mut calendar =
            MakeupForm::new(course.id(), None, Vec::new(), crate::test_support::t0());
        calendar.mode = crate::bot::form::InputMode::Calendar(today);
        forms.push(calendar);
        for form in forms {
            let (_, keyboard) =
                makeup_form_view(&form, &timezone, crate::test_support::t0()).unwrap();
            keyboards.push(keyboard);
        }

        for step in [
            TermsStep::Makeup,
            TermsStep::Policy,
            TermsStep::Deadline,
            TermsStep::Penalty,
            TermsStep::Period,
            TermsStep::Periods,
            TermsStep::DurationDate,
            TermsStep::DurationConfirm {
                selected: assignment.deadline_at() + chrono::Duration::days(10),
                periods: 2,
            },
            TermsStep::Summary,
        ] {
            let (_, keyboard) = terms_form_view(
                &TermsForm::new(terms.clone(), step),
                &timezone,
                crate::test_support::t0(),
            )
            .unwrap();
            keyboards.push(keyboard);
        }

        keyboards.extend(admin_section_keyboards());
        for keyboard in keyboards {
            for button in keyboard.inline_keyboard.into_iter().flatten() {
                use teloxide::types::InlineKeyboardButtonKind;
                match button.kind {
                    InlineKeyboardButtonKind::CallbackData(data) => {
                        assert!(
                            callbacks::parse(&data).is_some(),
                            "button {:?} sends {data}, which the callback parser rejects",
                            button.text,
                        );
                        assert!(data.len() <= 64, "{data} exceeds the Telegram limit");
                    }
                    InlineKeyboardButtonKind::Url(url) => {
                        assert!(
                            matches!(
                                url.as_str(),
                                "https://t.me/student_name" | "tg://user?id=12345"
                            ),
                            "unexpected Telegram URL: {url}"
                        );
                    }
                    kind => panic!("unverified button kind: {kind:?}"),
                }
            }
        }
        for keyboard in [student_keyboard(), teacher_keyboard()] {
            for button in keyboard.keyboard.into_iter().flatten() {
                assert!(
                    menu_action(&button.text).is_some(),
                    "menu button {:?} is not recognised",
                    button.text
                );
            }
        }
    }

    #[test]
    fn the_attempts_keyboard_speaks_the_language_of_the_step_that_sent_it() {
        for step in [FlowAction::MaxAttempts, FlowAction::ExtraAttempts] {
            let json = serde_json::to_value(attempts_keyboard(step)).unwrap();
            let third = json["inline_keyboard"][0][2]["callback_data"]
                .as_str()
                .unwrap();

            assert_eq!(
                callbacks::parse(third),
                Some(CallbackAction::Flow(step(AmountChoice::Preset(3))))
            );
        }
    }

    #[test]
    fn review_callbacks_carry_the_submission_the_buttons_belong_to() {
        let submission_id = SubmissionId::new();
        let keyboard = review_keyboard(
            ReviewedWork {
                submission_id,
                course_id: TeachingCourseId::new(),
                assignment_id: AssignmentId::new(),
                student_id: UserId::new(),
            },
            ReviewButtons {
                accept: Some(texts::BUTTON_ACCEPT.to_owned()),
                rework: true,
                submissions: 1,
            },
        );
        let json = serde_json::to_value(keyboard).unwrap();
        let accept = json["inline_keyboard"][0][0]["callback_data"]
            .as_str()
            .unwrap();
        let reject = json["inline_keyboard"][0][1]["callback_data"]
            .as_str()
            .unwrap();
        let rework = json["inline_keyboard"][1][0]["callback_data"]
            .as_str()
            .unwrap();
        assert_eq!(
            callbacks::parse(rework),
            Some(CallbackAction::Flow(FlowAction::ReturnForRework(
                submission_id
            )))
        );

        assert_eq!(
            callbacks::parse(accept),
            Some(CallbackAction::Flow(FlowAction::Review {
                decision: crate::domain::ReviewDecision::Accept,
                submission_id,
            }))
        );
        assert_eq!(
            callbacks::parse(reject),
            Some(CallbackAction::Flow(FlowAction::Review {
                decision: crate::domain::ReviewDecision::Reject,
                submission_id,
            }))
        );
        assert!(accept.len() <= 64);
        assert!(reject.len() <= 64);
    }

    #[test]
    fn start_parses_with_and_without_an_invite_payload() {
        assert!(matches!(
            Command::parse("/start", "hw_test_bot"),
            Ok(Command::Start(payload)) if payload.is_empty()
        ));
        assert!(matches!(
            Command::parse("/start ci_payload", "hw_test_bot"),
            Ok(Command::Start(payload)) if payload == "ci_payload"
        ));
    }
}
