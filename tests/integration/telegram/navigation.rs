use std::time::Duration;

use hw_bot::app::ErrorCode;
use hw_bot::bot::{app_error_message, callbacks, texts};
use serde_json::json;
use wiremock::Mock;
use wiremock::matchers::{body_partial_json, method, path};

use super::flows::{manage_assignment, open_course, open_submission_prompt, pair};
use crate::harness::TestApp;
use crate::harness::telegram::*;
use crate::harness::telegram_scenario::TelegramScenario;

#[tokio::test]
async fn help_command_answers_with_the_help_of_the_registered_role() {
    let app = TestApp::start().await;
    let telegram = telegram_server(vec![message_update(1, app.teacher(), 1, "/help")]).await;
    let (cancellation, mut task) = start_bot(&app, &telegram);
    wait_for_sent_message_count(&telegram, 1).await;
    stop_bot(cancellation, &mut task).await;
    let requests = telegram.received_requests().await.unwrap();
    let sent = requests
        .iter()
        .find(|request| request.url.path() == "/bottest-token/SendMessage")
        .expect("help was sent");
    let body: serde_json::Value = sent.body_json().unwrap();
    let text = body["text"].as_str().unwrap();
    assert_eq!(body["chat_id"], app.teacher());
    assert!(text.starts_with(&texts::teacher_help()), "{text}");
}

#[tokio::test]
async fn a_replayable_button_of_an_inaccessible_message_opens_its_screen() {
    let app = TestApp::start().await;
    let telegram = TelegramScenario::new().await;
    let (cancellation, mut task) = start_bot(&app, &telegram.server);
    let student = app.student();
    telegram.message(student, "/tasks");
    telegram.flush(student).await;
    let open = telegram
        .button(student, &cb(callbacks::ASSIGNMENT_PREFIX, app.assignment()))
        .await;

    telegram.click_inaccessible(student, &open);
    telegram.flush(student).await;
    stop_bot(cancellation, &mut task).await;

    let body = app.fixture.assignment.body().as_str();
    let sent = telegram.texts(student);
    assert!(sent.iter().any(|text| text == body), "{sent:#?}");
}

#[tokio::test]
async fn the_bottom_menu_opens_a_screen_even_in_the_middle_of_a_dialogue() {
    let app = TestApp::start().await;
    let updates = vec![
        message_update(1, app.student(), 1, "/menu"),
        callback_update(
            2,
            app.student(),
            &format!("{}{}", callbacks::SUBMIT_PREFIX, app.assignment()),
            BOT_MESSAGE_ID,
        ),
        message_update(3, app.student(), 2, texts::BUTTON_QUEUE),
    ];
    let telegram = telegram_server(updates).await;
    let queue = Mock::given(method("POST"))
        .and(path("/bottest-token/SendMessage"))
        .and(body_partial_json(json!({
            "chat_id": app.student(),
            "text": texts::STUDENT_QUEUE_EMPTY
        })))
        .and(|request: &wiremock::Request| {
            has_callback_button(request, callbacks::MENU_ASSIGNMENTS)
        })
        .respond_with(telegram_message_response())
        .expect(1)
        .with_priority(1)
        .mount_as_scoped(&telegram)
        .await;
    let (cancellation, mut task) = start_bot(&app, &telegram);

    let observed = tokio::time::timeout(Duration::from_secs(5), queue.wait_until_satisfied()).await;
    stop_bot(cancellation, &mut task).await;
    let requests = recorded_requests(&telegram).await;
    observed.unwrap_or_else(|_| panic!("the queue screen did not open; requests:\n{requests}"));

    let submissions: i64 = sqlx::query_scalar("select count(*) from submissions")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(
        submissions, 0,
        "a menu button is not the text of a submission"
    );
}

#[tokio::test]
async fn replayable_inline_navigation_cancels_the_previous_input_flow() {
    let app = TestApp::start().await;
    let telegram = TelegramScenario::new().await;
    let (cancellation, mut task) = start_bot(&app, &telegram.server);
    open_submission_prompt(&app, &telegram).await;
    let assignments = telegram
        .button(app.student(), callbacks::MENU_ASSIGNMENTS)
        .await;

    telegram.click(app.student(), &assignments);
    telegram.flush(app.student()).await;
    telegram.message(app.student(), "https://example.test/pull/1");
    telegram.flush(app.student()).await;
    stop_bot(cancellation, &mut task).await;

    assert!(
        telegram
            .messages(app.student())
            .iter()
            .any(|message| message["text"] == texts::USE_THE_MENU)
    );
    let submissions: i64 = sqlx::query_scalar("select count(*) from submissions")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(submissions, 0, "navigation must cancel submission input");
}

#[tokio::test]
async fn the_first_start_in_a_fresh_chat_answers_with_the_menu() {
    let app = TestApp::start().await;
    let updates = vec![message_update(1, app.student(), 1, "/start")];
    let telegram = telegram_server(updates).await;
    let greeting = Mock::given(method("POST"))
        .and(path("/bottest-token/SendMessage"))
        .and(body_partial_json(json!({
            "chat_id": app.student(),
            "text": texts::home_greeting(app.fixture.student.display_name().as_str())
        })))
        .and(|request: &wiremock::Request| has_reply_button(request, texts::BUTTON_ASSIGNMENTS))
        .respond_with(telegram_message_response())
        .expect(1)
        .with_priority(1)
        .mount_as_scoped(&telegram)
        .await;
    let (cancellation, mut task) = start_bot(&app, &telegram);

    let observed =
        tokio::time::timeout(Duration::from_secs(5), greeting.wait_until_satisfied()).await;
    stop_bot(cancellation, &mut task).await;
    let requests = recorded_requests(&telegram).await;
    observed.unwrap_or_else(|_| panic!("/start did not answer; requests:\n{requests}"));
}

#[tokio::test]
async fn navigation_from_an_older_message_still_opens_the_screen() {
    let app = TestApp::start().await;
    let assignment = app.assignment();
    let telegram = crate::harness::telegram_scenario::TelegramScenario::new().await;
    let (cancellation, mut task) = start_bot(&app, &telegram.server);
    let course = open_course(&app, &telegram).await;
    let manage = telegram
        .click_button(app.teacher(), &cb(callbacks::MANAGE_PREFIX, assignment))
        .await;
    let attempts = telegram
        .button(
            app.teacher(),
            &cb(callbacks::ASSIGNMENT_STUDENTS_PREFIX, assignment),
        )
        .await;
    let files = telegram
        .button(app.teacher(), &cb(callbacks::FILES_PREFIX, assignment))
        .await;
    telegram.message(app.teacher(), "/menu");
    telegram.flush(app.teacher()).await;

    for button in [&course, &manage, &attempts] {
        telegram.click(app.teacher(), button);
        telegram.flush(app.teacher()).await;
    }
    telegram
        .button(
            app.teacher(),
            &pair(
                callbacks::STUDENT_WORK_PREFIX,
                assignment,
                app.fixture.student.id().as_uuid(),
            ),
        )
        .await;
    telegram.click(app.teacher(), &files);
    telegram.flush(app.teacher()).await;
    telegram.button(app.teacher(), callbacks::FILE_ADD).await;
    stop_bot(cancellation, &mut task).await;
    assert!(
        !telegram
            .messages(app.teacher())
            .iter()
            .any(|message| message["text"] == texts::STALE_BUTTON)
    );
}

#[tokio::test]
async fn a_course_of_several_groups_is_listed_by_its_subject_and_lists_the_groups_inside() {
    let app = TestApp::start().await;
    let second = app.add_group_to_course(&app.fixture.course).await;
    let telegram = TelegramScenario::new().await;
    let (cancellation, mut task) = start_bot(&app, &telegram.server);

    telegram.message(app.teacher(), "/courses");
    let course = telegram
        .button_with_text(
            app.teacher(),
            &texts::course_groups_button(app.fixture.subject.name().as_str(), 2),
        )
        .await;
    telegram.click(app.teacher(), &course);
    telegram
        .button(app.teacher(), &cb(callbacks::CREATE_PREFIX, app.course()))
        .await;
    stop_bot(cancellation, &mut task).await;

    let mut codes = vec![app.fixture.group.code().as_str(), second.code().as_str()];
    codes.sort_unstable();
    let header = texts::course_header(app.fixture.subject.name().as_str(), &codes);
    let sent: Vec<String> = telegram
        .messages(app.teacher())
        .iter()
        .filter_map(|message| message["text"].as_str().map(str::to_owned))
        .collect();
    assert!(
        sent.iter().any(|text| text.starts_with(&header)),
        "{sent:#?}"
    );
}

#[tokio::test]
async fn the_roster_button_of_the_subject_screen_lists_the_students_of_every_group() {
    let app = TestApp::start().await;
    let second = app.add_group_to_course(&app.fixture.course).await;
    let classmate = app
        .add_student_to_group("Second group student", &second)
        .await;
    let telegram = TelegramScenario::new().await;
    let (cancellation, mut task) = start_bot(&app, &telegram.server);

    open_course(&app, &telegram).await;
    let roster = telegram
        .button_with_text(app.teacher(), texts::BUTTON_ROSTER)
        .await;
    telegram.click(app.teacher(), &roster);
    let screen = telegram
        .button_after(
            app.teacher(),
            &cb(callbacks::GRADES_PREFIX, app.course()),
            roster.message_id,
        )
        .await;
    stop_bot(cancellation, &mut task).await;

    let message = telegram.message_by_id(app.teacher(), screen.message_id);
    let text = message["text"].as_str().unwrap();
    for student in [&app.fixture.student, &classmate] {
        assert!(text.contains(student.display_name().as_str()), "{text}");
    }
    let buttons: Vec<&str> = message["reply_markup"]["inline_keyboard"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|row| row.as_array().unwrap())
        .map(|button| button["callback_data"].as_str().unwrap())
        .collect();
    assert_eq!(
        buttons,
        [
            cb(callbacks::GRADES_PREFIX, app.course()),
            cb(callbacks::INVITE_PREFIX, app.course()),
            cb(callbacks::COURSE_PREFIX, app.course()),
        ]
    );
}

fn menu_returned_after_the_prompt(telegram: &TelegramScenario, user: i64) -> bool {
    let sent = telegram.messages(user);
    let prompt = sent
        .iter()
        .rposition(|message| message["text"] == texts::input_prompt(texts::SUBMISSION_PROMPT))
        .expect("the submission prompt was sent");
    sent[prompt + 1..]
        .iter()
        .any(|message| message["reply_markup"]["keyboard"].is_array())
}

#[tokio::test]
async fn a_mistyped_command_is_not_taken_as_the_text_of_a_submission() {
    let app = TestApp::start().await;
    let telegram = TelegramScenario::new().await;
    let (cancellation, mut task) = start_bot(&app, &telegram.server);

    open_submission_prompt(&app, &telegram).await;
    telegram.message(app.student(), "/Cancel");
    telegram.message(app.student(), "pull/1");
    telegram.flush(app.student()).await;
    stop_bot(cancellation, &mut task).await;

    let contents: Vec<String> = sqlx::query_scalar("select content from submissions")
        .fetch_all(&app.pool)
        .await
        .unwrap();
    assert_eq!(contents, ["pull/1"]);
}

#[tokio::test]
async fn a_link_hidden_behind_the_text_of_a_submission_is_kept() {
    let app = TestApp::start().await;
    let telegram = TelegramScenario::new().await;
    let (cancellation, mut task) = start_bot(&app, &telegram.server);

    open_submission_prompt(&app, &telegram).await;
    telegram.message_with(
        app.student(),
        json!({
            "text": "Мой PR готов",
            "entities": [{
                "type": "text_link",
                "offset": 4,
                "length": 2,
                "url": "https://github.com/org/repo/pull/7"
            }]
        }),
    );
    telegram.flush(app.student()).await;
    stop_bot(cancellation, &mut task).await;

    let contents: Vec<String> = sqlx::query_scalar("select content from submissions")
        .fetch_all(&app.pool)
        .await
        .unwrap();
    assert!(
        matches!(contents.as_slice(), [content] if content.contains("https://github.com/org/repo/pull/7")),
        "{contents:?}"
    );
}

#[tokio::test]
async fn tapping_submit_again_on_the_prompt_restarts_without_a_cancel_notice() {
    let app = TestApp::start().await;
    let telegram = TelegramScenario::new().await;
    let (cancellation, mut task) = start_bot(&app, &telegram.server);

    open_submission_prompt(&app, &telegram).await;
    telegram
        .click_button(
            app.student(),
            &cb(callbacks::SUBMIT_PREFIX, app.assignment()),
        )
        .await;
    stop_bot(cancellation, &mut task).await;

    let sent = telegram.messages(app.student());
    assert!(
        !sent
            .iter()
            .any(|message| message["text"] == texts::ACTION_CANCELLED),
        "{sent:#?}"
    );
    let prompts = sent
        .iter()
        .filter(|message| message["text"] == texts::input_prompt(texts::SUBMISSION_PROMPT))
        .count();
    assert_eq!(prompts, 2);
}

#[tokio::test]
async fn a_service_message_gets_no_answer() {
    let app = TestApp::start().await;
    let telegram = TelegramScenario::new().await;
    let (cancellation, mut task) = start_bot(&app, &telegram.server);

    telegram.message_with(
        app.teacher(),
        json!({
            "pinned_message": {
                "message_id": 7,
                "date": 1,
                "chat": { "id": app.teacher(), "type": "private" },
                "text": "pinned"
            }
        }),
    );
    telegram.flush(app.teacher()).await;
    stop_bot(cancellation, &mut task).await;

    let sent: Vec<_> = telegram
        .messages(app.teacher())
        .into_iter()
        .map(|message| message["text"].clone())
        .collect();
    assert_eq!(sent.len(), 1, "{sent:#?}");
}

#[tokio::test]
async fn an_unknown_command_outside_a_flow_does_not_offer_to_cancel() {
    let app = TestApp::start().await;
    let telegram = TelegramScenario::new().await;
    let (cancellation, mut task) = start_bot(&app, &telegram.server);

    telegram.message(app.teacher(), "/stop");
    telegram.flush(app.teacher()).await;
    stop_bot(cancellation, &mut task).await;

    assert_eq!(
        telegram.messages(app.teacher())[0]["text"],
        texts::UNKNOWN_COMMAND
    );
}

#[tokio::test]
async fn an_unknown_command_inside_a_flow_offers_to_cancel() {
    let app = TestApp::start().await;
    let telegram = TelegramScenario::new().await;
    let (cancellation, mut task) = start_bot(&app, &telegram.server);

    open_submission_prompt(&app, &telegram).await;
    let before = telegram.messages(app.student()).len();
    telegram.message(app.student(), "/stop");
    telegram.flush(app.student()).await;
    stop_bot(cancellation, &mut task).await;

    assert_eq!(
        telegram.messages(app.student())[before]["text"],
        texts::UNKNOWN_COMMAND_IN_FLOW
    );
}

#[tokio::test]
async fn leaving_the_submission_prompt_by_a_button_brings_the_menu_back() {
    let app = TestApp::start().await;
    let telegram = TelegramScenario::new().await;
    let (cancellation, mut task) = start_bot(&app, &telegram.server);

    open_submission_prompt(&app, &telegram).await;
    telegram
        .click_button(app.student(), callbacks::MENU_ASSIGNMENTS)
        .await;
    stop_bot(cancellation, &mut task).await;

    assert!(
        menu_returned_after_the_prompt(&telegram, app.student()),
        "{:#?}",
        telegram.messages(app.student())
    );
}

#[tokio::test]
async fn leaving_the_submission_prompt_by_a_command_brings_the_menu_back() {
    let app = TestApp::start().await;
    let telegram = TelegramScenario::new().await;
    let (cancellation, mut task) = start_bot(&app, &telegram.server);

    open_submission_prompt(&app, &telegram).await;
    telegram.message(app.student(), "/queue");
    telegram.flush(app.student()).await;
    stop_bot(cancellation, &mut task).await;

    assert!(
        menu_returned_after_the_prompt(&telegram, app.student()),
        "{:#?}",
        telegram.messages(app.student())
    );
}

#[tokio::test]
async fn the_teacher_card_names_the_moment_of_publication_rather_than_a_deadline() {
    let app = TestApp::start().await;
    let telegram = TelegramScenario::new().await;
    let (cancellation, mut task) = start_bot(&app, &telegram.server);

    manage_assignment(&app, &telegram, app.assignment()).await;
    stop_bot(cancellation, &mut task).await;

    let published_at = app
        .fixture
        .assignment
        .published_at()
        .expect("the fixture assignment is published");
    let line = texts::published_line(&vladivostok().format_moment(published_at));
    let sent: Vec<String> = telegram
        .messages(app.teacher())
        .iter()
        .filter_map(|message| message["text"].as_str().map(str::to_owned))
        .collect();
    assert!(sent.iter().any(|text| text.contains(&line)), "{sent:#?}");
}

fn student_profile(app: &TestApp, telegram: &TelegramScenario) -> Option<String> {
    let header = texts::profile_header(
        app.fixture.student.display_name().as_str(),
        texts::role_name(app.fixture.student.role()),
    );
    telegram
        .texts(app.student())
        .into_iter()
        .find(|text| text.starts_with(&header))
}

#[tokio::test]
async fn the_profile_command_names_the_group_and_counts_the_active_assignments() {
    let app = TestApp::start().await;
    let telegram = TelegramScenario::new().await;
    let (cancellation, mut task) = start_bot(&app, &telegram.server);

    telegram.message(app.student(), "/profile");
    telegram.flush(app.student()).await;
    stop_bot(cancellation, &mut task).await;

    let profile = student_profile(&app, &telegram).expect("the profile is shown");
    assert!(
        profile.contains(&texts::profile_group(app.fixture.group.code().as_str())),
        "{profile}"
    );
    assert!(
        profile.contains(&texts::profile_active_assignments(1)),
        "{profile}"
    );
}

#[tokio::test]
async fn the_profile_button_of_the_menu_opens_the_profile() {
    let app = TestApp::start().await;
    let telegram = TelegramScenario::new().await;
    let (cancellation, mut task) = start_bot(&app, &telegram.server);

    telegram.message(app.student(), "/queue");
    telegram
        .click_button(app.student(), callbacks::MENU_PROFILE)
        .await;
    stop_bot(cancellation, &mut task).await;

    assert!(
        student_profile(&app, &telegram).is_some(),
        "{:#?}",
        telegram.texts(app.student())
    );
}

#[tokio::test]
async fn the_profile_of_a_teacher_counts_their_subjects_and_the_review_queue() {
    let app = TestApp::start().await;
    app.add_subject_course("Algorithms").await;
    app.queued_submission(app.student(), "pull/1").await;
    let telegram = TelegramScenario::new().await;
    let (cancellation, mut task) = start_bot(&app, &telegram.server);

    telegram.message(app.teacher(), "/profile");
    telegram.flush(app.teacher()).await;
    stop_bot(cancellation, &mut task).await;

    let header = texts::profile_header(
        app.fixture.teacher.display_name().as_str(),
        texts::role_name(app.fixture.teacher.role()),
    );
    let sent = telegram.texts(app.teacher());
    let profile = sent
        .iter()
        .find(|text| text.starts_with(&header))
        .unwrap_or_else(|| panic!("the profile is not shown: {sent:#?}"));
    assert!(profile.contains(&texts::profile_courses(2)), "{profile}");
    assert!(
        profile.contains(&texts::profile_review_queue(1)),
        "{profile}"
    );
}

#[tokio::test]
async fn a_profile_whose_statistics_cannot_be_read_is_still_shown() {
    let app = TestApp::start().await;
    sqlx::query("alter table submissions rename to submissions_unavailable")
        .execute(&app.pool)
        .await
        .unwrap();
    let telegram = TelegramScenario::new().await;
    let (cancellation, mut task) = start_bot(&app, &telegram.server);

    telegram.message(app.student(), "/profile");
    telegram.flush(app.student()).await;
    stop_bot(cancellation, &mut task).await;

    let sent = telegram.texts(app.student());
    assert!(student_profile(&app, &telegram).is_some(), "{sent:#?}");
    assert!(
        !sent.contains(&app_error_message(ErrorCode::InternalError).to_owned()),
        "{sent:#?}"
    );
}

fn group_message_update(update_id: u32, user_id: i64, text: &str) -> serde_json::Value {
    let mut update = message_update(update_id, user_id, update_id as i32, text);
    update["message"]["chat"] = json!({ "id": -1_000_500, "type": "group", "title": "Поток" });
    update
}

#[tokio::test]
async fn in_a_group_the_bot_answers_commands_only() {
    let app = TestApp::start().await;
    let telegram = telegram_server(vec![
        group_message_update(1, app.student(), "Всем привет"),
        group_message_update(2, app.student(), "/help"),
    ])
    .await;
    let (cancellation, mut task) = start_bot(&app, &telegram);

    wait_for_sent_message_count(&telegram, 1).await;
    stop_bot(cancellation, &mut task).await;

    let sent: Vec<serde_json::Value> = telegram
        .received_requests()
        .await
        .unwrap()
        .iter()
        .filter(|request| request.url.path() == "/bottest-token/SendMessage")
        .map(|request| request.body_json().unwrap())
        .collect();
    assert_eq!(sent.len(), 1, "{sent:#?}");
    assert_eq!(sent[0]["text"], texts::PRIVATE_CHATS_ONLY);
}

#[tokio::test]
async fn the_profile_of_a_student_names_the_subjects_they_are_enrolled_in() {
    let app = TestApp::start().await;
    app.add_subject_course("Android").await;
    let telegram = TelegramScenario::new().await;
    let (cancellation, mut task) = start_bot(&app, &telegram.server);

    telegram.message(app.student(), "/profile");
    telegram.flush(app.student()).await;
    stop_bot(cancellation, &mut task).await;

    let profile = student_profile(&app, &telegram).expect("the profile is shown");
    let subjects = texts::chosen_subjects(&["Android", app.fixture.subject.name().as_str()]);
    assert!(profile.contains(&subjects), "{profile}");
}

#[tokio::test]
async fn the_profile_of_a_student_without_subjects_says_none_is_chosen() {
    let app = TestApp::start().await;
    sqlx::query("delete from teaching_course_students")
        .execute(&app.pool)
        .await
        .unwrap();
    let telegram = TelegramScenario::new().await;
    let (cancellation, mut task) = start_bot(&app, &telegram.server);

    telegram.message(app.student(), "/profile");
    telegram.flush(app.student()).await;
    stop_bot(cancellation, &mut task).await;

    let profile = student_profile(&app, &telegram).expect("the profile is shown");
    assert!(profile.contains(&texts::chosen_subjects(&[])), "{profile}");
}

#[tokio::test]
async fn the_profile_of_a_teacher_lists_no_chosen_subjects() {
    let app = TestApp::start().await;
    let telegram = TelegramScenario::new().await;
    let (cancellation, mut task) = start_bot(&app, &telegram.server);

    telegram.message(app.teacher(), "/profile");
    telegram.flush(app.teacher()).await;
    stop_bot(cancellation, &mut task).await;

    let sent = telegram.texts(app.teacher());
    assert!(
        !sent
            .iter()
            .any(|text| text.contains(&texts::chosen_subjects(&[]))),
        "{sent:#?}"
    );
}

#[tokio::test]
async fn a_profile_whose_subjects_cannot_be_read_is_shown_without_them() {
    let app = TestApp::start().await;
    sqlx::query("alter table teaching_course_students rename to enrollments_unavailable")
        .execute(&app.pool)
        .await
        .unwrap();
    let telegram = TelegramScenario::new().await;
    let (cancellation, mut task) = start_bot(&app, &telegram.server);

    telegram.message(app.student(), "/profile");
    telegram.flush(app.student()).await;
    stop_bot(cancellation, &mut task).await;

    let sent = telegram.texts(app.student());
    let profile = student_profile(&app, &telegram).unwrap_or_else(|| panic!("{sent:#?}"));
    assert!(
        !profile.contains(&texts::chosen_subjects(&[app
            .fixture
            .subject
            .name()
            .as_str()])),
        "{profile}"
    );
    assert!(
        !sent.contains(&app_error_message(ErrorCode::InternalError).to_owned()),
        "{sent:#?}"
    );
}
