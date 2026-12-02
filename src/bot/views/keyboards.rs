use std::collections::BTreeSet;

use chrono::{DateTime, Datelike, NaiveDate, Utc};
use teloxide::types::{InlineKeyboardButton, InlineKeyboardMarkup, KeyboardButton, KeyboardMarkup};

use super::render::button_label;
use crate::app::{
    AssignmentStudentSummary, CourseStudent, OfferedCourse, PendingSubmission, StudentAssignment,
    StudentAssignmentState, StudentWork, SubjectQueue, TeachingCourseDetails,
};
use crate::bot::assignment_form::{
    AssignmentTerms, CompleteTerms, TermsForm, TermsStep, TermsTarget,
};
use crate::bot::callbacks::{
    AdminNav, AmountChoice, CallbackAction, DeadlineAction, FlowAction, GradingChoice,
    InformationalAction, LatePolicyChoice, MakeupChoice, MakeupFormAction, PageTarget,
    ReplayableAction, ScreenAction, TermsAction,
};
use crate::bot::form::{Form, InputMode};
use crate::bot::makeup_form::{MakeupForm, MakeupStep};
use crate::bot::texts;
use crate::bot::timezone::BotTimezone;
use crate::domain::{
    Assignment, AssignmentId, AssignmentStatus, CourseMakeup, DeductedFrom, Grading,
    ReviewDecision, Role, StoredFileMetadata, StudentGroup, StudentGroupId, SubjectId,
    SubmissionId, SubmissionKind, SubmissionStatus, TeachingCourseId, UserId,
};

pub(super) type Row = Vec<InlineKeyboardButton>;

pub(super) fn button(label: impl Into<String>, data: impl Into<String>) -> InlineKeyboardButton {
    InlineKeyboardButton::callback(label, data)
}

pub(super) fn row(label: impl Into<String>, data: impl Into<String>) -> Row {
    vec![button(label, data)]
}

fn deadline_callback(action: DeadlineAction) -> String {
    FlowAction::Deadline(action).callback()
}

fn terms_callback(action: TermsAction) -> String {
    FlowAction::Terms(action).callback()
}

fn makeup_form_callback(action: MakeupFormAction) -> String {
    FlowAction::MakeupForm(action).callback()
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum MenuAction {
    Assignments,
    Archive,
    Queue,
    Review,
    Courses,
    Sandbox,
    Admin,
    Profile,
    Help,
}

pub(crate) fn menu_action(text: &str) -> Option<MenuAction> {
    match text.trim() {
        texts::BUTTON_ASSIGNMENTS => Some(MenuAction::Assignments),
        texts::BUTTON_ARCHIVE => Some(MenuAction::Archive),
        texts::BUTTON_QUEUE => Some(MenuAction::Queue),
        texts::BUTTON_REVIEW => Some(MenuAction::Review),
        texts::BUTTON_COURSES => Some(MenuAction::Courses),
        texts::BUTTON_SANDBOX => Some(MenuAction::Sandbox),
        texts::BUTTON_ADMIN => Some(MenuAction::Admin),
        texts::BUTTON_PROFILE => Some(MenuAction::Profile),
        texts::BUTTON_HELP => Some(MenuAction::Help),
        _ => None,
    }
}

pub(crate) fn main_keyboard(role: Role) -> KeyboardMarkup {
    match role {
        Role::Student { .. } => student_keyboard(),
        Role::Teacher => teacher_keyboard(),
        Role::Admin => admin_keyboard(),
    }
}

pub(crate) fn main_menu(role: Role, pending: Option<u32>) -> InlineKeyboardMarkup {
    match role {
        Role::Student { .. } => student_menu(),
        Role::Teacher => teacher_menu(pending),
        Role::Admin => {
            let mut menu = teacher_menu(pending);
            menu.inline_keyboard.push(row(
                texts::BUTTON_ADMIN,
                ReplayableAction::Admin(AdminNav::Home).callback(),
            ));
            menu
        }
    }
}

pub(crate) fn student_keyboard() -> KeyboardMarkup {
    bottom_menu(vec![
        vec![
            KeyboardButton::new(texts::BUTTON_ASSIGNMENTS),
            KeyboardButton::new(texts::BUTTON_QUEUE),
        ],
        vec![
            KeyboardButton::new(texts::BUTTON_ARCHIVE),
            KeyboardButton::new(texts::BUTTON_PROFILE),
        ],
        vec![KeyboardButton::new(texts::BUTTON_HELP)],
    ])
}

pub(crate) fn teacher_keyboard() -> KeyboardMarkup {
    bottom_menu(vec![
        vec![KeyboardButton::new(texts::BUTTON_REVIEW)],
        vec![
            KeyboardButton::new(texts::BUTTON_COURSES),
            KeyboardButton::new(texts::BUTTON_PROFILE),
        ],
        vec![
            KeyboardButton::new(texts::BUTTON_SANDBOX),
            KeyboardButton::new(texts::BUTTON_HELP),
        ],
    ])
}

pub(crate) fn admin_keyboard() -> KeyboardMarkup {
    bottom_menu(vec![
        vec![KeyboardButton::new(texts::BUTTON_REVIEW)],
        vec![
            KeyboardButton::new(texts::BUTTON_COURSES),
            KeyboardButton::new(texts::BUTTON_ADMIN),
        ],
        vec![
            KeyboardButton::new(texts::BUTTON_SANDBOX),
            KeyboardButton::new(texts::BUTTON_PROFILE),
        ],
        vec![KeyboardButton::new(texts::BUTTON_HELP)],
    ])
}

fn bottom_menu(rows: Vec<Vec<KeyboardButton>>) -> KeyboardMarkup {
    KeyboardMarkup::new(rows)
        .resize_keyboard()
        .persistent()
        .input_field_placeholder(texts::MENU_PLACEHOLDER)
}

pub(crate) fn student_menu() -> InlineKeyboardMarkup {
    InlineKeyboardMarkup::new(vec![
        row(
            texts::BUTTON_ASSIGNMENTS,
            ReplayableAction::Page(PageTarget::Assignments, 0).callback(),
        ),
        vec![
            button(
                texts::BUTTON_QUEUE,
                ReplayableAction::Page(PageTarget::QueuePlaces, 0).callback(),
            ),
            button(
                texts::BUTTON_ARCHIVE,
                ReplayableAction::Page(PageTarget::Archive, 0).callback(),
            ),
        ],
        row(texts::BUTTON_PROFILE, ReplayableAction::Profile.callback()),
    ])
}

pub(crate) fn teacher_menu(pending: Option<u32>) -> InlineKeyboardMarkup {
    let review_label =
        pending.map_or_else(|| texts::BUTTON_REVIEW.to_owned(), texts::review_button);
    InlineKeyboardMarkup::new(vec![
        row(review_label, ReplayableAction::ReviewHub.callback()),
        row(
            texts::BUTTON_COURSES,
            ReplayableAction::Page(PageTarget::Courses, 0).callback(),
        ),
        row(texts::BUTTON_PROFILE, ReplayableAction::Profile.callback()),
    ])
}

pub(crate) fn student_assignments_keyboard(
    assignments: &[StudentAssignment],
    target: PageTarget,
    page: u32,
    next: Option<u32>,
) -> InlineKeyboardMarkup {
    let rows = assignments.iter().map(|item| {
        row(
            button_label(&texts::assignment_button(
                item.subject.name().as_str(),
                item.assignment.title().as_str(),
            )),
            ReplayableAction::Assignment(item.assignment.id()).callback(),
        )
    });
    paginated_keyboard(InlineKeyboardMarkup::new(rows), target, page, next)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum AssignmentAction {
    Submit(SubmissionKind),
    Withdraw(SubmissionId),
}

pub(crate) fn student_assignment_keyboard(
    assignment: &Assignment,
    history: bool,
    action: Option<AssignmentAction>,
) -> InlineKeyboardMarkup {
    let mut rows = Vec::new();
    if history {
        rows.push(row(
            texts::BUTTON_HISTORY,
            PageTarget::History(assignment.id()).callback(0),
        ));
    }
    match action {
        Some(AssignmentAction::Submit(button)) => {
            let label = match button {
                SubmissionKind::Regular => texts::BUTTON_SUBMIT,
                SubmissionKind::Makeup => texts::BUTTON_SUBMIT_MAKEUP,
            };
            rows.push(row(
                label,
                ReplayableAction::StartSubmission(assignment.id(), button).callback(),
            ));
        }
        Some(AssignmentAction::Withdraw(submission_id)) => rows.push(row(
            texts::BUTTON_WITHDRAW,
            ReplayableAction::StartWithdrawal(submission_id).callback(),
        )),
        None => {}
    }
    let (back_label, back_target) = if assignment.status() == AssignmentStatus::Archived {
        (texts::BUTTON_BACK_TO_ARCHIVE, PageTarget::Archive)
    } else {
        (texts::BUTTON_BACK_TO_ASSIGNMENTS, PageTarget::Assignments)
    };
    rows.push(row(
        back_label,
        ReplayableAction::Page(back_target, 0).callback(),
    ));
    InlineKeyboardMarkup::new(rows)
}

pub(crate) fn withdrawal_hint_keyboard(submission_id: SubmissionId) -> InlineKeyboardMarkup {
    InlineKeyboardMarkup::new([row(
        texts::BUTTON_WITHDRAW,
        ReplayableAction::StartWithdrawal(submission_id).callback(),
    )])
}

pub(crate) fn withdrawal_confirmation_keyboard(
    submission_id: SubmissionId,
    assignment_id: AssignmentId,
) -> InlineKeyboardMarkup {
    InlineKeyboardMarkup::new([
        row(
            texts::BUTTON_CONFIRM_WITHDRAWAL,
            ReplayableAction::ConfirmWithdrawal(submission_id).callback(),
        ),
        row(
            texts::BUTTON_KEEP_SUBMISSION,
            ReplayableAction::Assignment(assignment_id).callback(),
        ),
    ])
}

pub(crate) fn reopen_assignment_keyboard(assignment_id: AssignmentId) -> InlineKeyboardMarkup {
    InlineKeyboardMarkup::new([row(
        texts::BUTTON_REOPEN_ASSIGNMENT,
        ReplayableAction::Assignment(assignment_id).callback(),
    )])
}

pub(crate) fn submission_history_keyboard(
    assignment_id: AssignmentId,
    page: u32,
    next: Option<u32>,
) -> InlineKeyboardMarkup {
    paginated_keyboard(
        InlineKeyboardMarkup::new([row(
            texts::BUTTON_BACK_TO_ASSIGNMENT,
            ReplayableAction::Assignment(assignment_id).callback(),
        )]),
        PageTarget::History(assignment_id),
        page,
        next,
    )
}

pub(crate) struct ReviewButtons {
    pub(crate) accept: Option<String>,
    pub(crate) rework: bool,
    pub(crate) submissions: u16,
}

pub(crate) struct ReviewedWork {
    pub(crate) submission_id: SubmissionId,
    pub(crate) course_id: TeachingCourseId,
    pub(crate) assignment_id: AssignmentId,
    pub(crate) student_id: UserId,
}

pub(crate) fn review_keyboard(work: ReviewedWork, buttons: ReviewButtons) -> InlineKeyboardMarkup {
    let ReviewedWork {
        submission_id,
        course_id,
        assignment_id,
        student_id,
    } = work;
    let review = |decision| {
        FlowAction::Review {
            decision,
            submission_id,
        }
        .callback()
    };
    let accept = buttons
        .accept
        .map(|label| button(label, review(ReviewDecision::Accept)));
    let reject = button(texts::BUTTON_REJECT, review(ReviewDecision::Reject));
    let mut rows = vec![accept.into_iter().chain([reject]).collect()];
    if buttons.rework {
        rows.push(row(
            texts::BUTTON_RETURN_FOR_REWORK,
            FlowAction::ReturnForRework(submission_id).callback(),
        ));
    }
    rows.push(vec![student_contact_button(course_id, student_id)]);
    if buttons.submissions > 1 {
        rows.push(row(
            texts::all_submissions_button(buttons.submissions),
            InformationalAction::OpenStudentWork {
                assignment_id,
                student_id,
            }
            .callback(),
        ));
    }
    InlineKeyboardMarkup::new(rows)
}

pub(crate) fn student_work_keyboard(work: &StudentWork) -> InlineKeyboardMarkup {
    let assignment_id = work.assignment.id();
    let student_id = work.student.id();
    let attempts: Vec<_> = work
        .submissions
        .items
        .iter()
        .filter(|row| row.status != SubmissionStatus::Withdrawn)
        .map(|row| {
            button(
                texts::attempt_button(row.attempt_number),
                InformationalAction::Attempt(row.submission_id).callback(),
            )
        })
        .collect();
    let mut rows: Vec<Row> = attempts
        .chunks(ATTEMPT_BUTTONS_PER_ROW)
        .map(<[_]>::to_vec)
        .collect();
    if let Some(pending) = work.pending {
        rows.push(row(
            texts::BUTTON_REVIEW_FROM_HISTORY,
            ReplayableAction::ReviewFromHistory(pending).callback(),
        ));
    }
    rows.push(row(
        texts::BUTTON_GRANT_ATTEMPTS,
        ReplayableAction::GrantAttempts(assignment_id, student_id).callback(),
    ));
    rows.push(vec![student_contact_button(
        work.assignment.teaching_course_id(),
        student_id,
    )]);
    let page = |page| {
        InformationalAction::StudentWorkPage {
            assignment_id,
            student_id,
            page,
        }
        .callback()
    };
    let submissions = &work.submissions;
    let navigation: Row = if submissions.items.is_empty() && submissions.page > 0 {
        vec![button(texts::BUTTON_FIRST_PAGE, page(0))]
    } else {
        submissions
            .page
            .checked_sub(1)
            .map(|previous| button(texts::BUTTON_PREVIOUS_PAGE, page(previous)))
            .into_iter()
            .chain(
                submissions
                    .next_page
                    .map(|next| button(texts::BUTTON_NEXT_PAGE, page(next))),
            )
            .collect()
    };
    if !navigation.is_empty() {
        rows.push(navigation);
    }
    InlineKeyboardMarkup::new(rows)
}

const ATTEMPT_BUTTONS_PER_ROW: usize = 5;

pub(crate) fn student_work_assignments_keyboard(
    course_id: TeachingCourseId,
    student_id: UserId,
    assignments: &[StudentAssignmentState],
) -> InlineKeyboardMarkup {
    let mut rows: Vec<Row> = assignments
        .iter()
        .map(|state| {
            row(
                button_label(&texts::student_assignment_button(
                    state.assignment.status(),
                    state.assignment.title().as_str(),
                )),
                InformationalAction::OpenStudentWork {
                    assignment_id: state.assignment.id(),
                    student_id,
                }
                .callback(),
            )
        })
        .collect();
    rows.push(row(
        texts::BUTTON_BACK_TO_GRADES,
        ReplayableAction::Page(PageTarget::StudentGrades(course_id, student_id), 0).callback(),
    ));
    InlineKeyboardMarkup::new(rows)
}

pub(crate) fn review_hub_keyboard(
    queue: u32,
    subjects: &[SubjectQueue],
    makeups: u32,
) -> InlineKeyboardMarkup {
    let mut rows = Vec::new();
    if queue > 0 {
        rows.push(row(
            texts::queue_review_button(queue),
            ReplayableAction::NextReview(None).callback(),
        ));
    }
    if subjects.len() > 1 {
        rows.extend(subjects.iter().map(|subject| {
            row(
                button_label(&texts::subject_review_button(
                    &subject.subject_name,
                    subject.pending,
                )),
                ReplayableAction::NextReview(Some(subject.subject_id)).callback(),
            )
        }));
    }
    if makeups > 0 {
        rows.push(row(
            texts::makeup_review_button(makeups),
            ReplayableAction::NextMakeupReview.callback(),
        ));
    }
    if queue > 0 {
        rows.push(row(
            texts::BUTTON_REVIEW_LIST,
            ReplayableAction::Page(PageTarget::ReviewList, 0).callback(),
        ));
    }
    InlineKeyboardMarkup::new(rows)
}

pub(crate) fn queue_followup_keyboard(
    subject: Option<SubjectId>,
    left: Option<u32>,
) -> InlineKeyboardMarkup {
    let mut rows = Vec::new();
    if left != Some(0) {
        rows.push(row(
            texts::BUTTON_NEXT_REVIEW,
            ReplayableAction::NextReview(subject).callback(),
        ));
    }
    rows.push(row(
        texts::BUTTON_REVIEW_HUB,
        ReplayableAction::ReviewHub.callback(),
    ));
    InlineKeyboardMarkup::new(rows)
}

pub(crate) fn list_followup_keyboard() -> InlineKeyboardMarkup {
    InlineKeyboardMarkup::new(vec![
        row(
            texts::BUTTON_BACK_TO_REVIEW_LIST,
            ReplayableAction::Page(PageTarget::ReviewList, 0).callback(),
        ),
        row(
            texts::BUTTON_IN_ORDER,
            ReplayableAction::NextReview(None).callback(),
        ),
    ])
}

pub(crate) fn review_list_keyboard(
    submissions: &[PendingSubmission],
    page: u32,
    next: Option<u32>,
) -> InlineKeyboardMarkup {
    let rows = submissions.iter().map(|submission| {
        row(
            button_label(&texts::pending_submission_button(
                &submission.student_name,
                &submission.assignment_title,
            )),
            ReplayableAction::PickReview(submission.submission_id).callback(),
        )
    });
    paginated_keyboard(
        InlineKeyboardMarkup::new(rows),
        PageTarget::ReviewList,
        page,
        next,
    )
}

pub(crate) struct MakeupFollowupButtons {
    pub(crate) next_makeup: bool,
    pub(crate) grant_attempt: bool,
}

pub(crate) fn makeup_followup_keyboard(buttons: MakeupFollowupButtons) -> InlineKeyboardMarkup {
    let mut rows = Vec::new();
    if buttons.next_makeup {
        rows.push(row(
            texts::BUTTON_NEXT_MAKEUP,
            ReplayableAction::NextMakeupReview.callback(),
        ));
    }
    if buttons.grant_attempt {
        rows.push(row(
            texts::BUTTON_GRANT_MAKEUP,
            ScreenAction::GrantMakeupAttempt.callback(),
        ));
    }
    InlineKeyboardMarkup::new(rows)
}

pub(crate) fn review_decision_keyboard(submission_id: SubmissionId) -> InlineKeyboardMarkup {
    InlineKeyboardMarkup::new(vec![row(
        texts::BUTTON_CHANGE_DECISION,
        FlowAction::ChangeReviewDecision(submission_id).callback(),
    )])
}

fn student_contact_button(course_id: TeachingCourseId, student_id: UserId) -> InlineKeyboardButton {
    let target = InformationalAction::StudentContact {
        course_id,
        student_id,
    };
    button(texts::BUTTON_STUDENT_CONTACT, target.callback())
}

pub(crate) fn student_grades_keyboard(
    course_id: TeachingCourseId,
    group_id: StudentGroupId,
    student_id: UserId,
    grant_makeup: bool,
) -> InlineKeyboardMarkup {
    let mut rows = vec![
        vec![student_contact_button(course_id, student_id)],
        row(
            texts::BUTTON_STUDENT_ASSIGNMENTS,
            ReplayableAction::Page(PageTarget::StudentAssignments(course_id, student_id), 0)
                .callback(),
        ),
    ];
    if grant_makeup {
        rows.push(row(
            texts::BUTTON_GRANT_MAKEUP,
            ScreenAction::GrantMakeupAttempt.callback(),
        ));
    }
    rows.push(row(
        texts::BUTTON_BACK_TO_STUDENTS,
        ReplayableAction::Page(PageTarget::Gradebook(course_id, group_id), 0).callback(),
    ));
    InlineKeyboardMarkup::new(rows)
}

pub(crate) fn contact_keyboard(
    target: InformationalAction,
    url: Option<reqwest::Url>,
    refresh: &str,
) -> InlineKeyboardMarkup {
    let mut rows = Vec::new();
    if let Some(url) = url {
        rows.push(vec![InlineKeyboardButton::url(
            texts::BUTTON_OPEN_TELEGRAM,
            url,
        )]);
    }
    rows.push(row(refresh, target.callback()));
    InlineKeyboardMarkup::new(rows)
}

pub(crate) fn sandbox_keyboard(
    submissions: &[PendingSubmission],
    page: u32,
    next: Option<u32>,
) -> InlineKeyboardMarkup {
    let rows = submissions.iter().map(|submission| {
        row(
            button_label(&texts::pending_submission_button(
                &submission.student_name,
                &submission.assignment_title,
            )),
            ReplayableAction::OpenSandboxReview(submission.submission_id).callback(),
        )
    });
    let mut keyboard = paginated_keyboard(
        InlineKeyboardMarkup::new(rows),
        PageTarget::Sandbox,
        page,
        next,
    );
    keyboard.inline_keyboard.push(vec![
        button(
            texts::BUTTON_ACCEPT_ALL,
            ScreenAction::BulkReview(ReviewDecision::Accept).callback(),
        ),
        button(
            texts::BUTTON_REJECT_ALL,
            ScreenAction::BulkReview(ReviewDecision::Reject).callback(),
        ),
    ]);
    keyboard
}

pub(crate) fn course_label(course: &TeachingCourseDetails) -> String {
    let subject = course.subject.name().as_str();
    match course.groups.as_slice() {
        [group] => texts::course_button(subject, group.code().as_str()),
        groups => texts::course_groups_button(subject, groups.len()),
    }
}

pub(crate) fn courses_keyboard(courses: &[TeachingCourseDetails]) -> InlineKeyboardMarkup {
    InlineKeyboardMarkup::new(courses.iter().map(|course| {
        row(
            button_label(&course_label(course)),
            ReplayableAction::Page(PageTarget::Course(course.course.id()), 0).callback(),
        )
    }))
}

pub(crate) fn closed_courses_row() -> Row {
    row(
        texts::BUTTON_CLOSED_COURSES,
        ReplayableAction::Page(PageTarget::ClosedCourses, 0).callback(),
    )
}

pub(crate) fn back_to_courses_row() -> Row {
    row(
        texts::BUTTON_BACK_TO_COURSES,
        ReplayableAction::Page(PageTarget::Courses, 0).callback(),
    )
}

pub(crate) fn course_assignments_keyboard(
    course_id: TeachingCourseId,
    assignments: &[Assignment],
    makeup: Option<CourseMakeup>,
    timezone: &BotTimezone,
    closed: bool,
) -> InlineKeyboardMarkup {
    let mut rows: Vec<Row> = assignments
        .iter()
        .map(|assignment| {
            row(
                button_label(&texts::course_assignment_button(
                    texts::assignment_status_icon(assignment.status()),
                    assignment.title().as_str(),
                )),
                ReplayableAction::ManageAssignment(assignment.id()).callback(),
            )
        })
        .collect();
    if !closed {
        rows.push(row(
            texts::BUTTON_CREATE_ASSIGNMENT,
            ReplayableAction::StartAssignmentCreation(course_id).callback(),
        ));
    }
    rows.extend([
        row(
            texts::BUTTON_GRADEBOOK,
            ReplayableAction::Gradebook(course_id).callback(),
        ),
        row(
            texts::BUTTON_GRADE_SHEET,
            InformationalAction::GradeSheet { course_id }.callback(),
        ),
        row(
            texts::BUTTON_ROSTER,
            ReplayableAction::Page(PageTarget::Roster(course_id), 0).callback(),
        ),
    ]);
    if closed {
        rows.push(row(
            texts::BUTTON_BACK_TO_COURSES,
            ReplayableAction::Page(PageTarget::ClosedCourses, 0).callback(),
        ));
        return InlineKeyboardMarkup::new(rows);
    }
    rows.extend([
        row(
            makeup.map_or_else(
                || texts::BUTTON_MAKEUP_OFF.to_owned(),
                |makeup| {
                    texts::makeup_button(
                        &texts::until(&timezone.format_until_short(makeup.until())),
                        makeup.attempts(),
                    )
                },
            ),
            ReplayableAction::CourseMakeup(course_id).callback(),
        ),
        row(
            texts::BUTTON_COURSE_INVITE,
            ReplayableAction::CourseInvite(course_id).callback(),
        ),
        row(
            texts::BUTTON_BACK_TO_COURSES,
            ReplayableAction::Page(PageTarget::Courses, 0).callback(),
        ),
    ]);

    InlineKeyboardMarkup::new(rows)
}

pub(crate) fn assignment_actions_keyboard(
    assignment: &Assignment,
    course_closed: bool,
) -> InlineKeyboardMarkup {
    let assignment_id = assignment.id();
    let publish = |label| row(label, ScreenAction::Publish(assignment_id).callback());
    let archive = || {
        row(
            texts::BUTTON_ARCHIVE_ASSIGNMENT,
            ScreenAction::Archive(assignment_id).callback(),
        )
    };

    let mut rows = match (assignment.status(), course_closed) {
        (AssignmentStatus::Draft, false) => vec![publish(texts::BUTTON_PUBLISH), archive()],
        (AssignmentStatus::Draft, true) => vec![archive()],
        (AssignmentStatus::Published, _) => vec![archive()],
        (AssignmentStatus::Archived, false) => vec![publish(texts::BUTTON_PUBLISH_AGAIN)],
        (AssignmentStatus::Archived, true) => Vec::new(),
    };
    if assignment.status() != AssignmentStatus::Archived {
        rows.push(row(
            texts::BUTTON_EDIT_DATES,
            ScreenAction::ChangeDeadline(assignment_id).callback(),
        ));
    }
    rows.extend([
        row(
            texts::BUTTON_FILES,
            ReplayableAction::AssignmentFiles(assignment_id).callback(),
        ),
        row(
            texts::BUTTON_STUDENT_WORKS,
            ReplayableAction::Page(PageTarget::Students(assignment_id), 0).callback(),
        ),
        row(
            texts::BUTTON_BACK_TO_COURSE_ASSIGNMENTS,
            ReplayableAction::Page(PageTarget::Course(assignment.teaching_course_id()), 0)
                .callback(),
        ),
    ]);

    InlineKeyboardMarkup::new(rows)
}

fn date_input_rows() -> [Row; 2] {
    [
        row(
            texts::BUTTON_CALENDAR,
            deadline_callback(DeadlineAction::Calendar),
        ),
        row(
            texts::BUTTON_MANUAL,
            deadline_callback(DeadlineAction::Manual),
        ),
    ]
}

pub(crate) fn deadline_options_keyboard(
    timezone: &BotTimezone,
    now: DateTime<Utc>,
) -> InlineKeyboardMarkup {
    let preset = |label: &str, date: Option<NaiveDate>| {
        date.map(|date| {
            row(
                texts::date_preset(label, &timezone.format_date(date)),
                deadline_callback(DeadlineAction::Pick(date)),
            )
        })
    };
    let mut rows: Vec<Row> = [
        preset(texts::PRESET_WEEK, timezone.in_days(now, 7)),
        preset(texts::PRESET_TWO_WEEKS, timezone.in_days(now, 14)),
        preset(texts::PRESET_MONTH, timezone.in_months(now, 1)),
    ]
    .into_iter()
    .flatten()
    .collect();
    rows.extend(date_input_rows());

    InlineKeyboardMarkup::new(rows)
}

fn duration_options_keyboard(
    terms: &AssignmentTerms,
    deadline: DateTime<Utc>,
    timezone: &BotTimezone,
) -> InlineKeyboardMarkup {
    let mut rows = duration_presets(terms, deadline, timezone).unwrap_or_default();
    rows.extend(date_input_rows());

    InlineKeyboardMarkup::new(rows)
}

fn duration_presets(
    terms: &AssignmentTerms,
    deadline: DateTime<Utc>,
    timezone: &BotTimezone,
) -> Option<Vec<Row>> {
    let policy = terms.preview_policy(1)?;
    let presets = [
        (
            texts::PRESET_WEEK_AFTER,
            deadline.checked_add_signed(chrono::Duration::days(7)),
        ),
        (
            texts::PRESET_TWO_WEEKS_AFTER,
            deadline.checked_add_signed(chrono::Duration::days(14)),
        ),
        (texts::PRESET_MONTH_AFTER, timezone.add_months(deadline, 1)),
    ];
    let mut rows: Vec<(u16, Row)> = presets
        .into_iter()
        .rev()
        .filter_map(|(label, at)| {
            let periods = u16::try_from(policy.periods_to_close_at(deadline, at?)).ok()?;
            let closes_at = terms.preview_policy(periods).and_then(|policy| {
                policy.validate_horizon(deadline).ok()?;
                policy.closes_at(deadline).ok()
            })?;
            let button = row(
                texts::date_preset(
                    label,
                    &texts::until(&timezone.format_until_short(closes_at)),
                ),
                FlowAction::DurationPeriods(periods).callback(),
            );
            Some((periods, button))
        })
        .collect();
    rows.dedup_by_key(|(periods, _)| *periods);
    Some(rows.into_iter().rev().map(|(_, row)| row).collect())
}

pub(crate) fn calendar_keyboard(month: NaiveDate, today: NaiveDate) -> InlineKeyboardMarkup {
    let noop = || CallbackAction::Noop.callback();
    let blank = || button("·", noop());
    let turn = |label: &str, month: NaiveDate| {
        button(label, deadline_callback(DeadlineAction::Month(month)))
    };
    let pick =
        |label: String, day: NaiveDate| button(label, deadline_callback(DeadlineAction::Pick(day)));
    let first = month.with_day(1).unwrap_or(month);
    let previous = first.checked_sub_months(chrono::Months::new(1));
    let next = first.checked_add_months(chrono::Months::new(1));

    let back = match previous {
        Some(previous) if previous >= today.with_day(1).unwrap_or(today) => turn("◀️", previous),
        _ => blank(),
    };
    let forward = next.map_or_else(blank, |next| turn("▶️", next));
    let title = format!(
        "{} {}",
        texts::MONTHS[(first.month() - 1) as usize],
        first.year()
    );

    let mut rows = vec![
        vec![back, button(title, noop()), forward],
        texts::WEEKDAYS
            .into_iter()
            .map(|day| button(day, noop()))
            .collect(),
    ];

    let mut week = vec![blank(); first.weekday().num_days_from_monday() as usize];
    let mut day = first;
    while day.month() == first.month() {
        week.push(if day < today {
            blank()
        } else if day == today {
            pick(format!("»{}", day.day()), day)
        } else {
            pick(day.day().to_string(), day)
        });
        if week.len() == 7 {
            rows.push(std::mem::take(&mut week));
        }
        let Some(tomorrow) = day.succ_opt() else {
            break;
        };
        day = tomorrow;
    }
    if !week.is_empty() {
        week.resize(7, blank());
        rows.push(week);
    }
    rows.push(row(
        texts::BUTTON_DATE_OPTIONS,
        deadline_callback(DeadlineAction::Options),
    ));

    InlineKeyboardMarkup::new(rows)
}

pub(crate) fn attempts_keyboard(step: fn(AmountChoice) -> FlowAction) -> InlineKeyboardMarkup {
    let amount = |amount: u16| {
        button(
            amount.to_string(),
            step(AmountChoice::Preset(amount)).callback(),
        )
    };

    InlineKeyboardMarkup::new(vec![
        [1, 2, 3].into_iter().map(amount).collect(),
        [5, 10].into_iter().map(amount).collect(),
        row(
            texts::BUTTON_OTHER_AMOUNT,
            step(AmountChoice::Manual).callback(),
        ),
    ])
}

pub(crate) fn grading_keyboard() -> InlineKeyboardMarkup {
    let grading = |choice| FlowAction::Grading(choice).callback();
    let preset = |max_score: u16| {
        button(
            texts::scale_button(max_score),
            grading(GradingChoice::Preset(max_score)),
        )
    };

    InlineKeyboardMarkup::new(vec![
        vec![preset(5), preset(10)],
        row(
            texts::BUTTON_OTHER_MAX_SCORE,
            grading(GradingChoice::Manual),
        ),
        row(texts::BUTTON_PASS_FAIL, grading(GradingChoice::PassFail)),
    ])
}

pub(crate) fn late_policy_keyboard() -> InlineKeyboardMarkup {
    let policy = |choice| FlowAction::LatePolicy(choice).callback();
    InlineKeyboardMarkup::new(vec![
        row(texts::BUTTON_STRICT, policy(LatePolicyChoice::Strict)),
        row(
            texts::BUTTON_LATE_WORK_SCORE,
            policy(LatePolicyChoice::Penalty(DeductedFrom::WorkScore)),
        ),
        row(
            texts::BUTTON_LATE_COURSE_TOTAL,
            policy(LatePolicyChoice::Penalty(DeductedFrom::CourseTotal)),
        ),
    ])
}

pub(crate) fn penalty_keyboard(period_days: u16) -> InlineKeyboardMarkup {
    InlineKeyboardMarkup::new(vec![
        [1, 2]
            .into_iter()
            .map(|points| {
                button(
                    texts::penalty_button(points),
                    FlowAction::Penalty(AmountChoice::Preset(points)).callback(),
                )
            })
            .collect(),
        row(
            texts::BUTTON_OTHER_AMOUNT,
            FlowAction::Penalty(AmountChoice::Manual).callback(),
        ),
        row(
            texts::period_button(period_days),
            FlowAction::PenaltyPeriod.callback(),
        ),
    ])
}

pub(crate) fn terms_keyboard(
    terms: &AssignmentTerms,
    complete: &CompleteTerms,
    timezone: &BotTimezone,
) -> InlineKeyboardMarkup {
    let creating = matches!(terms.target, TermsTarget::Create(_));
    let mut rows = vec![
        row(
            if creating {
                texts::BUTTON_SAVE_DRAFT
            } else {
                texts::BUTTON_SAVE_TERMS
            },
            terms_callback(TermsAction::Save),
        ),
        row(
            format!(
                "{} {}",
                texts::SUBMIT_UNTIL,
                texts::until(&timezone.format_until_short(complete.deadline_at))
            ),
            terms_callback(TermsAction::Deadline),
        ),
    ];
    if let Some(policy) = complete.late_policy {
        rows.push(vec![
            button(
                format!("{} −{}", texts::PENALTY_LABEL, policy.penalty_per_period()),
                terms_callback(TermsAction::Penalty),
            ),
            button(
                texts::period_summary(policy.period_days()),
                terms_callback(TermsAction::Period),
            ),
        ]);
        rows.push(row(
            format!(
                "{} {}",
                texts::LATENESS_LABEL,
                texts::lateness_duration(policy.period_days(), policy.max_periods())
            ),
            terms_callback(TermsAction::Periods),
        ));
    }
    if terms.grading().is_scored() {
        rows.push(row(
            match terms.deducted_from {
                Some(DeductedFrom::WorkScore) => texts::BUTTON_POLICY_WORK_SCORE,
                Some(DeductedFrom::CourseTotal) => texts::BUTTON_POLICY_COURSE_TOTAL,
                None => texts::BUTTON_POLICY_STRICT,
            },
            terms_callback(TermsAction::Policy),
        ));
    }
    if terms.makeup_enabled {
        rows.push(row(
            texts::makeup_terms_line(terms.makeup, terms.grading()),
            terms_callback(TermsAction::Makeup),
        ));
    }
    rows.push(row(
        if creating {
            texts::BUTTON_CANCEL_CREATION
        } else {
            texts::BUTTON_CANCEL_TERMS
        },
        terms_callback(TermsAction::Cancel),
    ));

    InlineKeyboardMarkup::new(rows)
}

pub(crate) fn makeup_answer_keyboard(grading: Grading, hint: Option<u16>) -> InlineKeyboardMarkup {
    let answer = |label: String, choice: MakeupChoice| {
        button(label, FlowAction::MakeupAnswer(choice).callback())
    };
    let mut rows: Vec<Row> = match grading.max_score() {
        Some(max_score) if max_score <= SCORE_BUTTONS_LIMIT => (1..=max_score)
            .collect::<Vec<_>>()
            .chunks(5)
            .map(|chunk| {
                chunk
                    .iter()
                    .map(|&credit| answer(credit.to_string(), MakeupChoice::Credit(credit)))
                    .collect()
            })
            .collect(),
        Some(_) => vec![vec![answer(
            texts::BUTTON_OTHER_AMOUNT.to_owned(),
            MakeupChoice::Manual,
        )]],
        None => vec![vec![answer(
            texts::BUTTON_OFFER_MAKEUP.to_owned(),
            MakeupChoice::PassFail,
        )]],
    };
    if let Some(credit) = hint.filter(|_| grading.is_scored()) {
        rows.push(vec![answer(
            texts::makeup_hint_button(credit),
            MakeupChoice::Credit(credit),
        )]);
    }
    rows.push(vec![answer(
        texts::BUTTON_NO_MAKEUP.to_owned(),
        MakeupChoice::NotOffered,
    )]);
    InlineKeyboardMarkup::new(rows)
}

pub(crate) fn makeup_attempts_keyboard() -> InlineKeyboardMarkup {
    let amount = |amount: u16| {
        button(
            amount.to_string(),
            FlowAction::MakeupAttempts(AmountChoice::Preset(amount)).callback(),
        )
    };

    InlineKeyboardMarkup::new(vec![
        [1, 2, 3, 5].into_iter().map(amount).collect(),
        row(
            texts::BUTTON_OTHER_AMOUNT,
            FlowAction::MakeupAttempts(AmountChoice::Manual).callback(),
        ),
    ])
}

fn makeup_summary_keyboard(form: &MakeupForm, timezone: &BotTimezone) -> InlineKeyboardMarkup {
    let mut rows = vec![row(
        texts::BUTTON_SAVE_MAKEUP,
        makeup_form_callback(MakeupFormAction::Save),
    )];
    if let (false, Some(until), Some(attempts)) = (form.disabling, form.until, form.attempts) {
        rows.push(row(
            texts::makeup_date_button(&texts::until(&timezone.format_until_short(until))),
            makeup_form_callback(MakeupFormAction::Date),
        ));
        rows.push(row(
            texts::makeup_attempts_button(attempts),
            makeup_form_callback(MakeupFormAction::Attempts),
        ));
    }
    if form.active {
        rows.push(row(
            if form.disabling {
                texts::BUTTON_KEEP_MAKEUP
            } else {
                texts::BUTTON_DISABLE_MAKEUP
            },
            makeup_form_callback(MakeupFormAction::Disable),
        ));
    }
    rows.push(row(
        texts::BUTTON_CANCEL_MAKEUP,
        makeup_form_callback(MakeupFormAction::Cancel),
    ));
    InlineKeyboardMarkup::new(rows)
}

pub(super) fn makeup_form_keyboard(
    form: &MakeupForm,
    timezone: &BotTimezone,
    now: DateTime<Utc>,
) -> Option<InlineKeyboardMarkup> {
    let mut keyboard = match form.step {
        MakeupStep::Date => match form.mode {
            InputMode::Calendar(month) => {
                calendar_keyboard(month, timezone.first_date_ending_after(now))
            }
            InputMode::Buttons | InputMode::Manual => deadline_options_keyboard(timezone, now),
        },
        MakeupStep::Attempts => makeup_attempts_keyboard(),
        MakeupStep::Scale(_) => makeup_answer_keyboard(form.current_scale()?.grading, None),
        MakeupStep::Summary => makeup_summary_keyboard(form, timezone),
    };
    if form.can_go_back() {
        keyboard.inline_keyboard.push(row(
            texts::BUTTON_BACK,
            makeup_form_callback(MakeupFormAction::Back),
        ));
    }
    Some(keyboard)
}

pub(crate) fn terms_exit_keyboard() -> InlineKeyboardMarkup {
    InlineKeyboardMarkup::new(vec![
        row(texts::BUTTON_STAY, terms_callback(TermsAction::Stay)),
        row(texts::BUTTON_EXIT, terms_callback(TermsAction::Exit)),
    ])
}

pub(super) fn terms_form_keyboard(
    form: &TermsForm,
    timezone: &BotTimezone,
    now: DateTime<Utc>,
) -> Option<InlineKeyboardMarkup> {
    let terms = &form.terms;
    let calendar = |month, after| calendar_keyboard(month, timezone.first_date_ending_after(after));
    let mut keyboard = match form.step {
        TermsStep::Makeup => makeup_answer_keyboard(terms.grading(), terms.makeup_hint),
        TermsStep::Policy => late_policy_keyboard(),
        TermsStep::Deadline => match (form.mode, &terms.target) {
            (InputMode::Calendar(month), TermsTarget::Edit { created_at, .. }) => {
                calendar(month, *created_at)
            }
            (InputMode::Calendar(month), TermsTarget::Create(_)) => calendar(month, now),
            _ => deadline_options_keyboard(timezone, now),
        },
        TermsStep::DurationDate => {
            let deadline = terms.deadline_at?;
            match form.mode {
                InputMode::Calendar(month) => calendar(month, deadline),
                _ => duration_options_keyboard(terms, deadline, timezone),
            }
        }
        TermsStep::Penalty => penalty_keyboard(terms.period_days),
        TermsStep::Period => {
            let presets: Row = [7, 14]
                .into_iter()
                .filter(|days| terms.admits_period(*days))
                .map(|days| {
                    button(
                        texts::period_days_button(days),
                        FlowAction::PeriodDays(AmountChoice::Preset(days)).callback(),
                    )
                })
                .collect();
            let mut rows = Vec::new();
            if !presets.is_empty() {
                rows.push(presets);
            }
            rows.push(row(
                texts::BUTTON_OTHER_AMOUNT,
                FlowAction::PeriodDays(AmountChoice::Manual).callback(),
            ));
            InlineKeyboardMarkup::new(rows)
        }
        TermsStep::Periods => {
            let mut rows = Vec::new();
            if let Some(deadline) = terms.deadline_at {
                for periods in [1, 2, 4] {
                    let Some(closes_at) = terms.preview_policy(periods).and_then(|policy| {
                        policy.validate_horizon(deadline).ok()?;
                        policy.closes_at(deadline).ok()
                    }) else {
                        continue;
                    };
                    rows.push(row(
                        texts::periods_option(
                            &texts::lateness_duration(terms.period_days, periods),
                            &timezone.format_until_short(closes_at),
                        ),
                        FlowAction::Periods(AmountChoice::Preset(periods)).callback(),
                    ));
                }
            }
            rows.push(vec![
                button(
                    texts::BUTTON_OTHER_PERIODS,
                    FlowAction::Periods(AmountChoice::Manual).callback(),
                ),
                button(
                    texts::BUTTON_CALENDAR,
                    terms_callback(TermsAction::DurationDate),
                ),
            ]);
            InlineKeyboardMarkup::new(rows)
        }
        TermsStep::DurationConfirm { .. } => InlineKeyboardMarkup::new(vec![row(
            texts::BUTTON_APPLY_PERIODS,
            terms_callback(TermsAction::DurationApply),
        )]),
        TermsStep::Summary => terms_keyboard(terms, &terms.complete()?, timezone),
    };
    if form.mode != InputMode::Manual && form.can_go_back() {
        keyboard
            .inline_keyboard
            .push(row(texts::BUTTON_BACK, terms_callback(TermsAction::Back)));
    }
    Some(keyboard)
}

pub(crate) const SCORE_BUTTONS_LIMIT: u16 = 10;

/// Для длинной шкалы нужен ручной ввод: кнопки на весь диапазон `0..=100` не помещаются.
pub(crate) fn review_score_keyboard(
    submission_id: SubmissionId,
    max_score: u16,
) -> InlineKeyboardMarkup {
    let choose = |choice| {
        FlowAction::ReviewScore {
            submission_id,
            choice,
        }
        .callback()
    };
    let score = |score: u16| button(score.to_string(), choose(AmountChoice::Preset(score)));

    let mut rows: Vec<Row> = (0..=max_score)
        .collect::<Vec<_>>()
        .chunks(6)
        .map(|chunk| chunk.iter().copied().map(score).collect())
        .collect();
    rows.push(row(
        texts::BUTTON_OTHER_AMOUNT,
        choose(AmountChoice::Manual),
    ));

    InlineKeyboardMarkup::new(rows)
}

pub(crate) struct AssignmentFilesButtons {
    pub(crate) add: bool,
    pub(crate) creation_flow: bool,
}

pub(crate) fn assignment_files_keyboard(
    assignment: &Assignment,
    files: &[StoredFileMetadata],
    buttons: AssignmentFilesButtons,
) -> InlineKeyboardMarkup {
    let mut rows: Vec<Row> = files
        .iter()
        .enumerate()
        .map(|(index, file)| {
            vec![
                button(
                    button_label(&texts::file_button(file.filename().as_str())),
                    ScreenAction::OpenFile(index).callback(),
                ),
                button("🗑", ScreenAction::DeleteFile(index).callback()),
            ]
        })
        .collect();
    if buttons.add {
        rows.push(row(
            texts::BUTTON_ADD_FILE,
            ScreenAction::AddFile.callback(),
        ));
    }
    rows.push(if buttons.creation_flow {
        row(
            texts::BUTTON_FINISH_CREATION,
            ScreenAction::FinishFileCreation.callback(),
        )
    } else {
        row(
            texts::BUTTON_BACK_TO_ASSIGNMENT,
            ReplayableAction::ManageAssignment(assignment.id()).callback(),
        )
    });

    InlineKeyboardMarkup::new(rows)
}

pub(crate) fn confirm_file_deletion_keyboard() -> InlineKeyboardMarkup {
    InlineKeyboardMarkup::new(vec![vec![
        button(
            texts::BUTTON_DELETE,
            FlowAction::ConfirmFileDeletion.callback(),
        ),
        button(
            texts::BUTTON_CANCEL,
            FlowAction::CancelFileDeletion.callback(),
        ),
    ]])
}

pub(crate) fn course_invite_keyboard(course_id: TeachingCourseId) -> InlineKeyboardMarkup {
    InlineKeyboardMarkup::new(vec![
        row(
            texts::BUTTON_ROTATE_INVITE,
            ScreenAction::RotateCourseInvite.callback(),
        ),
        row(
            texts::BUTTON_BACK_TO_COURSE,
            ReplayableAction::Page(PageTarget::Course(course_id), 0).callback(),
        ),
    ])
}

pub(crate) fn confirm_invite_rotation_keyboard() -> InlineKeyboardMarkup {
    InlineKeyboardMarkup::new(vec![vec![
        button(
            texts::BUTTON_CONFIRM_ROTATE,
            FlowAction::ConfirmInviteRotation.callback(),
        ),
        button(
            texts::BUTTON_CANCEL,
            FlowAction::CancelInviteRotation.callback(),
        ),
    ]])
}

pub(crate) fn registration_groups_keyboard(groups: &[StudentGroup]) -> InlineKeyboardMarkup {
    InlineKeyboardMarkup::new(groups.iter().map(|group| {
        row(
            button_label(group.code().as_str()),
            FlowAction::RegistrationGroup(group.id()).callback(),
        )
    }))
}

pub(crate) fn assignment_groups_keyboard(
    groups: &[StudentGroup],
    selected: &BTreeSet<StudentGroupId>,
) -> InlineKeyboardMarkup {
    let mut rows: Vec<Row> = groups
        .iter()
        .map(|group| {
            row(
                button_label(&texts::group_choice_button(
                    group.code().as_str(),
                    selected.contains(&group.id()),
                )),
                FlowAction::AssignmentGroup(group.id()).callback(),
            )
        })
        .collect();
    rows.push(row(
        texts::BUTTON_GROUPS_DONE,
        FlowAction::AssignmentGroupsDone.callback(),
    ));
    InlineKeyboardMarkup::new(rows)
}

pub(crate) fn subjects_keyboard(
    courses: &[OfferedCourse],
    selected: &BTreeSet<TeachingCourseId>,
    toggle: fn(TeachingCourseId) -> FlowAction,
    done: FlowAction,
) -> InlineKeyboardMarkup {
    let mut rows: Vec<Row> = courses
        .iter()
        .map(|course| {
            row(
                button_label(&texts::subject_choice_button(
                    course.subject.name().as_str(),
                    selected.contains(&course.course_id),
                )),
                toggle(course.course_id).callback(),
            )
        })
        .collect();
    rows.push(row(texts::BUTTON_GROUPS_DONE, done.callback()));
    InlineKeyboardMarkup::new(rows)
}

pub(crate) fn roster_keyboard(course_id: TeachingCourseId, closed: bool) -> InlineKeyboardMarkup {
    let invite = (!closed).then(|| {
        row(
            texts::BUTTON_COURSE_INVITE,
            ReplayableAction::CourseInvite(course_id).callback(),
        )
    });
    let gradebook = row(
        texts::BUTTON_GRADEBOOK,
        ReplayableAction::Gradebook(course_id).callback(),
    );
    InlineKeyboardMarkup::new([gradebook].into_iter().chain(invite).chain([row(
        texts::BUTTON_BACK_TO_COURSE,
        ReplayableAction::Page(PageTarget::Course(course_id), 0).callback(),
    )]))
}

pub(crate) fn gradebook_groups_keyboard(
    course_id: TeachingCourseId,
    groups: &[StudentGroup],
) -> InlineKeyboardMarkup {
    let mut rows: Vec<Row> = groups
        .iter()
        .map(|group| {
            row(
                button_label(&texts::group_button(group.code().as_str())),
                ReplayableAction::Page(PageTarget::Gradebook(course_id, group.id()), 0).callback(),
            )
        })
        .collect();
    rows.push(row(
        texts::BUTTON_BACK_TO_COURSE,
        ReplayableAction::Page(PageTarget::Course(course_id), 0).callback(),
    ));
    InlineKeyboardMarkup::new(rows)
}

pub(crate) fn gradebook_students_keyboard(
    course_id: TeachingCourseId,
    students: &[CourseStudent],
) -> InlineKeyboardMarkup {
    students_keyboard(
        students.iter().map(|student| {
            (
                student.display_name.as_str(),
                FlowAction::SelectStudent(student.student_id).callback(),
            )
        }),
        row(
            texts::BUTTON_BACK_TO_COURSE,
            ReplayableAction::Page(PageTarget::Course(course_id), 0).callback(),
        ),
    )
}

pub(crate) fn assignment_students_keyboard(
    assignment_id: AssignmentId,
    students: &[AssignmentStudentSummary],
    with_groups: bool,
) -> InlineKeyboardMarkup {
    let names: Vec<String> = students
        .iter()
        .map(|item| {
            let name = item.student.display_name().as_str();
            if with_groups {
                texts::group_student(&item.group_code, name)
            } else {
                name.to_owned()
            }
        })
        .collect();
    students_keyboard(
        students.iter().zip(&names).map(|(item, name)| {
            (
                name.as_str(),
                InformationalAction::OpenStudentWork {
                    assignment_id,
                    student_id: item.student.id(),
                }
                .callback(),
            )
        }),
        row(
            texts::BUTTON_BACK_TO_ASSIGNMENT,
            ReplayableAction::ManageAssignment(assignment_id).callback(),
        ),
    )
}

fn students_keyboard<'a>(
    students: impl Iterator<Item = (&'a str, String)>,
    back: Row,
) -> InlineKeyboardMarkup {
    let mut rows: Vec<Row> = students
        .map(|(name, callback)| row(button_label(&texts::student_button(name)), callback))
        .collect();
    rows.push(back);

    InlineKeyboardMarkup::new(rows)
}

pub(crate) fn paginated_keyboard(
    mut keyboard: InlineKeyboardMarkup,
    target: PageTarget,
    page: u32,
    next: Option<u32>,
) -> InlineKeyboardMarkup {
    let previous = page
        .checked_sub(1)
        .map(|previous| button(texts::BUTTON_PREVIOUS_PAGE, target.callback(previous)));
    let next = next.map(|next| button(texts::BUTTON_NEXT_PAGE, target.callback(next)));
    let buttons: Row = previous.into_iter().chain(next).collect();
    if !buttons.is_empty() {
        keyboard.inline_keyboard.push(buttons);
    }
    keyboard
}

#[cfg(test)]
mod tests;
