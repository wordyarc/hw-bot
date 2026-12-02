use chrono::{Duration, Utc};
use hw_bot::app::{ErrorCode, WithdrawSubmission};
use hw_bot::bot::{app_error_message, callbacks, texts};
use hw_bot::db;
use hw_bot::domain::{Assignment, SubmissionId};
use hw_bot::test_support::{assignment as assignment_of, submission as submission_of};
use uuid::Uuid;

use super::flows::{
    encoded, open_fixture_student_grades, open_student_work, open_student_works, pair,
    student_card_header,
};
use crate::harness::telegram::*;
use crate::harness::telegram_scenario::{Button, TelegramScenario, callbacks_of};
use crate::harness::{TestApp, insert_assignment, out_of, submission_id, wall_clock_assignment};

fn work_callback(assignment: Uuid, student: Uuid) -> String {
    pair(callbacks::STUDENT_WORK_PREFIX, assignment, student)
}

fn page_callback(assignment: Uuid, student: Uuid, page: u32) -> String {
    format!(
        "{}:{page}",
        pair(callbacks::STUDENT_WORK_PAGE_PREFIX, assignment, student)
    )
}

fn attempt_callback(submission: Uuid) -> String {
    format!("{}{}", callbacks::ATTEMPT_TEXT_PREFIX, encoded(submission))
}

fn student(app: &TestApp) -> Uuid {
    app.fixture.student.id().as_uuid()
}

fn card_prefix(app: &TestApp, title: &str) -> String {
    texts::student_work_header(
        app.fixture.subject.name().as_str(),
        title,
        app.fixture.student.display_name().as_str(),
        app.fixture.group.code().as_str(),
        0,
        0,
    )
    .lines()
    .take(2)
    .collect::<Vec<_>>()
    .join("\n")
}

fn cards(app: &TestApp, telegram: &TelegramScenario, title: &str) -> Vec<String> {
    let prefix = card_prefix(app, title);
    telegram
        .texts(app.teacher())
        .into_iter()
        .filter(|text| text.starts_with(&prefix))
        .collect()
}

fn row_numbers(card: &str) -> Vec<u16> {
    card.lines()
        .filter_map(|line| line.strip_prefix('№'))
        .map(|line| line.split(' ').next().unwrap().parse().unwrap())
        .collect()
}

async fn submit(app: &TestApp, assignment: &Assignment, content: &str) -> Uuid {
    submission_id(
        &app.submit(assignment.id().as_uuid(), app.student(), content)
            .await
            .created(),
    )
}

async fn withdraw(app: &TestApp, submission: Uuid) {
    app.application
        .submissions
        .withdraw(WithdrawSubmission {
            submission_id: SubmissionId::from_uuid(submission),
            actor: app.student_actor(),
            withdrawn_at: Utc::now(),
        })
        .await
        .expect("the student withdraws");
}

async fn reject(app: &TestApp, submission: Uuid, comment: &str) {
    app.review(submission, app.teacher(), "reject", comment)
        .await
        .ok();
}

async fn rejected_history(app: &TestApp, rejected: u16) -> Assignment {
    let assignment = wall_clock_assignment(&app.fixture.course, &app.fixture.teacher)
        .title("Long history")
        .max_attempts(rejected + 1)
        .published()
        .build();
    insert_assignment(&app.pool, &assignment).await;
    for number in 1..=rejected {
        let submission = submit(app, &assignment, &format!("pull/{number}")).await;
        reject(app, submission, "Переделать").await;
    }
    assignment
}

async fn open_all_submissions(app: &TestApp, telegram: &TelegramScenario) -> Button {
    telegram.open_review_queue(app.teacher()).await;
    telegram
        .click_button(
            app.teacher(),
            &work_callback(app.assignment(), student(app)),
        )
        .await;
    telegram
        .button_matching(app.teacher(), |data| {
            data.starts_with(callbacks::ATTEMPT_TEXT_PREFIX)
        })
        .await
}

async fn decide_by_rejecting(app: &TestApp, telegram: &TelegramScenario, submission: Uuid) {
    telegram
        .click_button(
            app.teacher(),
            &cb(callbacks::REVIEW_REJECT_PREFIX, submission),
        )
        .await;
    telegram.message(app.teacher(), "Исправьте замечания");
    telegram.flush(app.teacher()).await;
}

#[tokio::test]
async fn opening_an_attempt_keeps_the_card_and_the_review() {
    let app = TestApp::start().await;
    let first = app.queued_submission(app.student(), "pull/first").await;
    reject(&app, first, "Нет тестов").await;
    let pending = app.queued_submission(app.student(), "pull/second").await;
    let telegram = TelegramScenario::new().await;
    let (cancellation, mut task) = start_bot(&app, &telegram.server);
    let card = open_all_submissions(&app, &telegram).await;
    let shown = telegram.message_by_id(app.teacher(), card.message_id);

    telegram
        .click_button(app.teacher(), &attempt_callback(first))
        .await;
    decide_by_rejecting(&app, &telegram, pending).await;
    stop_bot(cancellation, &mut task).await;

    assert!(
        telegram
            .texts(app.teacher())
            .iter()
            .any(|text| text.contains("pull/first") && text.contains("Нет тестов"))
    );
    assert_eq!(
        telegram.message_by_id(app.teacher(), card.message_id),
        shown
    );
    assert!(wait_for_review_result(&app.pool, pending).await.is_some());
}

#[tokio::test]
async fn an_attempt_withdrawn_after_the_card_was_shown_is_refused() {
    let app = TestApp::start().await;
    let pending = app.queued_submission(app.student(), "pull/first").await;
    let telegram = TelegramScenario::new().await;
    let (cancellation, mut task) = start_bot(&app, &telegram.server);
    open_student_work(&app, &telegram, app.assignment(), student(&app)).await;
    let attempt = telegram
        .button(app.teacher(), &attempt_callback(pending))
        .await;

    withdraw(&app, pending).await;
    telegram.click(app.teacher(), &attempt);
    telegram.flush(app.teacher()).await;
    stop_bot(cancellation, &mut task).await;

    assert!(
        telegram
            .texts(app.teacher())
            .contains(&app_error_message(ErrorCode::SubmissionAlreadyWithdrawn).to_owned())
    );
    assert!(
        telegram
            .texts(app.teacher())
            .iter()
            .all(|text| !text.contains("pull/first"))
    );
}

#[tokio::test]
async fn the_second_page_edits_the_card_itself() {
    let app = TestApp::start().await;
    let assignment = rejected_history(&app, 11).await;
    let telegram = TelegramScenario::new().await;
    let (cancellation, mut task) = start_bot(&app, &telegram.server);
    open_student_work(&app, &telegram, assignment.id().as_uuid(), student(&app)).await;
    let next = telegram
        .button(
            app.teacher(),
            &page_callback(assignment.id().as_uuid(), student(&app), 1),
        )
        .await;

    telegram.click(app.teacher(), &next);
    telegram.flush(app.teacher()).await;
    stop_bot(cancellation, &mut task).await;

    let cards = cards(&app, &telegram, "Long history");
    assert_eq!(cards.len(), 1, "{cards:#?}");
    let edited = telegram.message_by_id(app.teacher(), next.message_id);
    assert_eq!(row_numbers(edited["text"].as_str().unwrap()), [1]);
}

#[tokio::test]
async fn a_card_that_cannot_be_edited_gets_its_page_as_a_new_message() {
    let app = TestApp::start().await;
    let assignment = rejected_history(&app, 11).await;
    let telegram = TelegramScenario::new().await;
    let (cancellation, mut task) = start_bot(&app, &telegram.server);
    open_student_work(&app, &telegram, assignment.id().as_uuid(), student(&app)).await;
    let next = telegram
        .button(
            app.teacher(),
            &page_callback(assignment.id().as_uuid(), student(&app), 1),
        )
        .await;

    telegram.delete(app.teacher(), next.message_id);
    telegram.click(app.teacher(), &next);
    telegram.flush(app.teacher()).await;
    stop_bot(cancellation, &mut task).await;

    let cards = cards(&app, &telegram, "Long history");
    assert_eq!(cards.len(), 2, "{cards:#?}");
    assert_eq!(row_numbers(&cards[1]), [1]);
}

#[tokio::test]
async fn a_page_beyond_the_last_says_the_page_is_empty_and_leads_to_the_first() {
    let app = TestApp::start().await;
    let first = app.queued_submission(app.student(), "pull/first").await;
    reject(&app, first, "Переделать").await;
    app.queued_submission(app.student(), "pull/second").await;
    let telegram = TelegramScenario::new().await;
    let (cancellation, mut task) = start_bot(&app, &telegram.server);
    open_student_work(&app, &telegram, app.assignment(), student(&app)).await;
    let beyond = telegram
        .button(app.teacher(), &attempt_callback(first))
        .await
        .with_data(page_callback(app.assignment(), student(&app), 5));

    telegram.click(app.teacher(), &beyond);
    telegram.flush(app.teacher()).await;
    stop_bot(cancellation, &mut task).await;

    let edited = telegram.message_by_id(app.teacher(), beyond.message_id);
    let text = edited["text"].as_str().unwrap();
    assert!(text.contains(texts::STUDENT_WORK_PAGE_EMPTY), "{text}");
    assert!(!text.contains(texts::STUDENT_WORK_EMPTY), "{text}");
    assert_eq!(
        callbacks_of(&edited)
            .into_iter()
            .filter(|data| data.starts_with(callbacks::STUDENT_WORK_PAGE_PREFIX))
            .collect::<Vec<_>>(),
        [page_callback(app.assignment(), student(&app), 0)]
    );
}

#[tokio::test]
async fn an_old_card_after_removal_from_the_course_is_refused_and_kept() {
    let app = TestApp::start().await;
    app.queued_submission(app.student(), "pull/first").await;
    let telegram = TelegramScenario::new().await;
    let (cancellation, mut task) = start_bot(&app, &telegram.server);
    open_student_work(&app, &telegram, app.assignment(), student(&app)).await;
    let page = telegram
        .button_matching(app.teacher(), |data| {
            data.starts_with(callbacks::ATTEMPT_TEXT_PREFIX)
        })
        .await
        .with_data(page_callback(app.assignment(), student(&app), 1));
    let shown = telegram.message_by_id(app.teacher(), page.message_id);

    app.add_course_teacher("Colleague").await;
    app.remove_course_teacher(&app.fixture.teacher).await;
    telegram.click(app.teacher(), &page);
    telegram.flush(app.teacher()).await;
    stop_bot(cancellation, &mut task).await;

    assert!(
        telegram
            .texts(app.teacher())
            .contains(&app_error_message(ErrorCode::PermissionDenied).to_owned())
    );
    assert_eq!(
        telegram.message_by_id(app.teacher(), page.message_id),
        shown
    );
}

async fn withdrawn_rejected_and_pending(app: &TestApp) -> Assignment {
    let assignment = wall_clock_assignment(&app.fixture.course, &app.fixture.teacher)
        .title("Three submissions")
        .max_attempts(3)
        .published()
        .build();
    insert_assignment(&app.pool, &assignment).await;
    let withdrawn = submit(app, &assignment, "pull/withdrawn-secret").await;
    withdraw(app, withdrawn).await;
    let rejected = submit(app, &assignment, "pull/rejected").await;
    reject(app, rejected, "Переделать").await;
    submit(app, &assignment, "pull/pending").await;
    assignment
}

#[tokio::test]
async fn the_card_numbers_submissions_like_the_student_history() {
    let app = TestApp::start().await;
    let assignment = withdrawn_rejected_and_pending(&app).await;
    let telegram = TelegramScenario::new().await;
    let (cancellation, mut task) = start_bot(&app, &telegram.server);

    open_student_work(&app, &telegram, assignment.id().as_uuid(), student(&app)).await;
    stop_bot(cancellation, &mut task).await;

    let cards = cards(&app, &telegram, "Three submissions");
    assert_eq!(row_numbers(&cards[0]), [3, 2, 1]);
    let history = app
        .application
        .assignments
        .submission_history(
            app.student_actor(),
            assignment.id(),
            hw_bot::pagination::PageRequest::new(0),
        )
        .await
        .unwrap();
    let student_numbers: Vec<u16> = history
        .submissions
        .items
        .iter()
        .map(|submission| submission.attempt_number())
        .collect();
    assert_eq!(row_numbers(&cards[0]), student_numbers);
}

#[tokio::test]
async fn the_text_of_a_withdrawn_submission_is_never_sent_to_the_teacher() {
    let app = TestApp::start().await;
    let assignment = withdrawn_rejected_and_pending(&app).await;
    let telegram = TelegramScenario::new().await;
    let (cancellation, mut task) = start_bot(&app, &telegram.server);

    open_student_work(&app, &telegram, assignment.id().as_uuid(), student(&app)).await;
    for button in telegram
        .messages(app.teacher())
        .iter()
        .flat_map(callbacks_of)
        .filter(|data| data.starts_with(callbacks::ATTEMPT_TEXT_PREFIX))
        .collect::<Vec<_>>()
    {
        telegram.click_button(app.teacher(), &button).await;
    }
    telegram
        .click_button(
            app.teacher(),
            &pair(
                callbacks::STUDENT_WORK_PREFIX,
                assignment.id().as_uuid(),
                student(&app),
            ),
        )
        .await;
    stop_bot(cancellation, &mut task).await;

    let texts = telegram.texts(app.teacher());
    assert!(texts.iter().any(|text| text.contains("pull/rejected")));
    assert!(
        texts.iter().all(|text| !text.contains("withdrawn-secret")),
        "{texts:#?}"
    );
}

#[tokio::test]
async fn a_student_of_the_works_list_opens_the_work_card() {
    let app = TestApp::start().await;
    let telegram = TelegramScenario::new().await;
    let (cancellation, mut task) = start_bot(&app, &telegram.server);

    open_student_work(&app, &telegram, app.assignment(), student(&app)).await;
    stop_bot(cancellation, &mut task).await;

    let cards = cards(&app, &telegram, app.fixture.assignment.title().as_str());
    assert_eq!(cards.len(), 1, "{:#?}", telegram.texts(app.teacher()));
    assert!(cards[0].contains(texts::STUDENT_WORK_EMPTY));
}

#[tokio::test]
async fn a_second_student_of_the_same_list_opens_another_card() {
    let app = TestApp::start().await;
    let other = app.add_student("Другой студент").await;
    let telegram = TelegramScenario::new().await;
    let (cancellation, mut task) = start_bot(&app, &telegram.server);
    open_student_works(&app, &telegram, app.assignment()).await;
    let first = telegram
        .button(
            app.teacher(),
            &work_callback(app.assignment(), student(&app)),
        )
        .await;
    let second = telegram
        .button(
            app.teacher(),
            &work_callback(app.assignment(), other.id().as_uuid()),
        )
        .await;

    telegram.click(app.teacher(), &first);
    telegram.flush(app.teacher()).await;
    telegram.click(app.teacher(), &second);
    telegram.flush(app.teacher()).await;
    stop_bot(cancellation, &mut task).await;

    let texts = telegram.texts(app.teacher());
    assert!(
        texts
            .iter()
            .any(|text| text.contains(&format!("👤 {}", other.display_name().as_str()))),
        "{texts:#?}"
    );
    assert!(!texts.contains(&texts::STALE_BUTTON.to_owned()));
}

#[tokio::test]
async fn a_grant_from_the_card_adds_an_attempt_to_its_student() {
    let app = TestApp::start().await;
    let telegram = TelegramScenario::new().await;
    let (cancellation, mut task) = start_bot(&app, &telegram.server);
    open_student_work(&app, &telegram, app.assignment(), student(&app)).await;

    telegram
        .click_button(
            app.teacher(),
            &pair(
                callbacks::GRANT_ATTEMPTS_PREFIX,
                app.assignment(),
                student(&app),
            ),
        )
        .await;
    telegram
        .click_button(
            app.teacher(),
            &cb(callbacks::EXTRA_ATTEMPTS_AMOUNT_PREFIX, 1),
        )
        .await;
    stop_bot(cancellation, &mut task).await;

    assert!(wait_for_extra_attempts(&app.pool, app.assignment(), student(&app), 1).await);
}

#[tokio::test]
async fn a_grant_from_an_old_card_after_removal_from_the_course_is_refused_without_the_question() {
    let app = TestApp::start().await;
    let telegram = TelegramScenario::new().await;
    let (cancellation, mut task) = start_bot(&app, &telegram.server);
    open_student_work(&app, &telegram, app.assignment(), student(&app)).await;
    let grant = telegram
        .button_matching(app.teacher(), |data| {
            data.starts_with(callbacks::GRANT_ATTEMPTS_PREFIX)
        })
        .await;

    app.add_course_teacher("Colleague").await;
    app.remove_course_teacher(&app.fixture.teacher).await;
    telegram.click(app.teacher(), &grant);
    telegram.flush(app.teacher()).await;
    stop_bot(cancellation, &mut task).await;

    let sent = telegram.texts(app.teacher());
    assert!(sent.contains(&app_error_message(ErrorCode::PermissionDenied).to_owned()));
    assert!(!sent.contains(&texts::EXTRA_ATTEMPTS_QUESTION.to_owned()));
}

#[tokio::test]
async fn a_grant_from_a_card_shown_before_a_restart_asks_for_the_amount() {
    let app = TestApp::start().await;
    let telegram = TelegramScenario::new().await;
    let (cancellation, mut task) = start_bot(&app, &telegram.server);
    telegram.message(app.teacher(), "/courses");
    let grant = telegram
        .button_matching(app.teacher(), |data| {
            data.starts_with(callbacks::COURSE_PREFIX)
        })
        .await
        .with_data(pair(
            callbacks::GRANT_ATTEMPTS_PREFIX,
            app.assignment(),
            student(&app),
        ));

    telegram.click(app.teacher(), &grant);
    telegram.flush(app.teacher()).await;
    telegram
        .click_button(
            app.teacher(),
            &cb(callbacks::EXTRA_ATTEMPTS_AMOUNT_PREFIX, 2),
        )
        .await;
    stop_bot(cancellation, &mut task).await;

    assert!(
        telegram
            .texts(app.teacher())
            .contains(&texts::EXTRA_ATTEMPTS_QUESTION.to_owned())
    );
    assert!(wait_for_extra_attempts(&app.pool, app.assignment(), student(&app), 2).await);
}

fn review_buttons(telegram: &TelegramScenario, app: &TestApp, submission: Uuid) -> Vec<String> {
    let reject = cb(callbacks::REVIEW_REJECT_PREFIX, submission);
    telegram
        .messages(app.teacher())
        .iter()
        .map(callbacks_of)
        .find(|buttons| buttons.contains(&reject))
        .expect("the review card was sent")
}

#[tokio::test]
async fn a_third_submission_after_a_withdrawal_counts_every_submission_on_the_button() {
    let app = TestApp::start().await;
    let withdrawn = app.queued_submission(app.student(), "pull/first").await;
    withdraw(&app, withdrawn).await;
    let rejected = app.queued_submission(app.student(), "pull/second").await;
    reject(&app, rejected, "Переделать").await;
    let pending = app.queued_submission(app.student(), "pull/third").await;
    let telegram = TelegramScenario::new().await;
    let (cancellation, mut task) = start_bot(&app, &telegram.server);

    telegram.open_review_queue(app.teacher()).await;
    let all = telegram
        .button_with_text(app.teacher(), &texts::all_submissions_button(3))
        .await;
    stop_bot(cancellation, &mut task).await;

    assert_eq!(all.data(), work_callback(app.assignment(), student(&app)));
    let attempt = texts::regular_attempt(2, app.fixture.assignment.max_attempts());
    assert!(
        telegram
            .texts(app.teacher())
            .iter()
            .any(|text| text.contains(&attempt))
    );
    assert!(review_buttons(&telegram, &app, pending).contains(&all.data().to_owned()));
}

#[tokio::test]
async fn a_first_submission_has_no_all_submissions_button() {
    let app = TestApp::start().await;
    let pending = app.queued_submission(app.student(), "pull/first").await;
    let telegram = TelegramScenario::new().await;
    let (cancellation, mut task) = start_bot(&app, &telegram.server);

    telegram.open_review_queue(app.teacher()).await;
    telegram
        .button(app.teacher(), &cb(callbacks::REVIEW_REJECT_PREFIX, pending))
        .await;
    stop_bot(cancellation, &mut task).await;

    assert!(
        review_buttons(&telegram, &app, pending)
            .iter()
            .all(|data| !data.starts_with(callbacks::STUDENT_WORK_PREFIX))
    );
}

#[tokio::test]
async fn a_decision_after_viewing_all_submissions_continues_the_review() {
    let app = TestApp::start().await;
    let first = app.queued_submission(app.student(), "pull/first").await;
    reject(&app, first, "Нет тестов").await;
    let pending = app.queued_submission(app.student(), "pull/second").await;
    let telegram = TelegramScenario::new().await;
    let (cancellation, mut task) = start_bot(&app, &telegram.server);
    open_all_submissions(&app, &telegram).await;

    decide_by_rejecting(&app, &telegram, pending).await;
    stop_bot(cancellation, &mut task).await;

    let (status, _, _) = wait_for_review_result(&app.pool, pending).await.unwrap();
    assert_eq!(status, "rejected");
}

#[tokio::test]
async fn paging_the_card_during_a_review_keeps_the_decision_buttons_working() {
    let app = TestApp::start().await;
    let assignment = rejected_history(&app, 10).await;
    let pending = submit(&app, &assignment, "pull/pending").await;
    let telegram = TelegramScenario::new().await;
    let (cancellation, mut task) = start_bot(&app, &telegram.server);
    telegram.open_review_queue(app.teacher()).await;
    telegram
        .click_button(
            app.teacher(),
            &work_callback(assignment.id().as_uuid(), student(&app)),
        )
        .await;
    let next = telegram
        .click_button(
            app.teacher(),
            &page_callback(assignment.id().as_uuid(), student(&app), 1),
        )
        .await;

    decide_by_rejecting(&app, &telegram, pending).await;
    stop_bot(cancellation, &mut task).await;

    let edited = telegram.message_by_id(app.teacher(), next.message_id);
    assert_eq!(row_numbers(edited["text"].as_str().unwrap()), [1]);
    let (status, _, _) = wait_for_review_result(&app.pool, pending).await.unwrap();
    assert_eq!(status, "rejected");
}

#[tokio::test]
async fn paging_the_card_keeps_a_typed_input_step() {
    let app = TestApp::start().await;
    let assignment = rejected_history(&app, 11).await;
    let telegram = TelegramScenario::new().await;
    let (cancellation, mut task) = start_bot(&app, &telegram.server);
    open_student_work(&app, &telegram, assignment.id().as_uuid(), student(&app)).await;
    let next = telegram
        .button(
            app.teacher(),
            &page_callback(assignment.id().as_uuid(), student(&app), 1),
        )
        .await;
    telegram
        .click_button(app.teacher(), &cb(callbacks::CREATE_PREFIX, app.course()))
        .await;

    telegram.click(app.teacher(), &next);
    telegram.flush(app.teacher()).await;
    telegram.message(app.teacher(), "Typed after paging");
    telegram.flush(app.teacher()).await;
    stop_bot(cancellation, &mut task).await;

    let texts = telegram.texts(app.teacher());
    assert!(
        texts
            .iter()
            .any(|text| text.contains(texts::ASSIGNMENT_BODY_PROMPT)),
        "{texts:#?}"
    );
    assert!(!texts.contains(&texts::DRAFT_DISCARDED.to_owned()));
}

#[tokio::test]
async fn reviewing_from_the_card_opens_the_review_of_the_pending_submission() {
    let app = TestApp::start().await;
    let pending = app.queued_submission(app.student(), "pull/first").await;
    let telegram = TelegramScenario::new().await;
    let (cancellation, mut task) = start_bot(&app, &telegram.server);
    open_student_work(&app, &telegram, app.assignment(), student(&app)).await;

    telegram
        .click_button(
            app.teacher(),
            &cb(callbacks::REVIEW_FROM_HISTORY_PREFIX, pending),
        )
        .await;
    telegram
        .button(app.teacher(), &cb(callbacks::REVIEW_REJECT_PREFIX, pending))
        .await;
    stop_bot(cancellation, &mut task).await;
}

#[tokio::test]
async fn reviewing_from_the_card_after_a_colleague_decided_is_refused() {
    let app = TestApp::start().await;
    let pending = app.queued_submission(app.student(), "pull/first").await;
    let colleague = app.add_course_teacher("Colleague").await;
    let telegram = TelegramScenario::new().await;
    let (cancellation, mut task) = start_bot(&app, &telegram.server);
    open_student_work(&app, &telegram, app.assignment(), student(&app)).await;
    let review = telegram
        .button(
            app.teacher(),
            &cb(callbacks::REVIEW_FROM_HISTORY_PREFIX, pending),
        )
        .await;

    app.review(
        pending,
        colleague.telegram_user_id().as_i64(),
        "accept",
        "Принято",
    )
    .await
    .ok();
    telegram.click(app.teacher(), &review);
    telegram.flush(app.teacher()).await;
    stop_bot(cancellation, &mut task).await;

    assert!(
        telegram
            .texts(app.teacher())
            .contains(&app_error_message(ErrorCode::SubmissionAlreadyReviewed).to_owned())
    );
    assert!(
        callbacks_of_all(&telegram, &app)
            .iter()
            .all(|data| *data != cb(callbacks::REVIEW_REJECT_PREFIX, pending))
    );
}

fn callbacks_of_all(telegram: &TelegramScenario, app: &TestApp) -> Vec<String> {
    telegram
        .messages(app.teacher())
        .iter()
        .flat_map(callbacks_of)
        .collect()
}

#[tokio::test]
async fn a_decision_from_the_card_sends_the_fresh_card_instead_of_the_queue() {
    let app = TestApp::start().await;
    let pending = app.queued_submission(app.student(), "pull/first").await;
    let telegram = TelegramScenario::new().await;
    let (cancellation, mut task) = start_bot(&app, &telegram.server);
    open_student_work(&app, &telegram, app.assignment(), student(&app)).await;
    telegram
        .click_button(
            app.teacher(),
            &cb(callbacks::REVIEW_FROM_HISTORY_PREFIX, pending),
        )
        .await;

    telegram
        .click_button(app.teacher(), &cb(callbacks::REVIEW_ACCEPT_PREFIX, pending))
        .await;
    telegram.message(app.teacher(), "Принято");
    telegram.flush(app.teacher()).await;
    stop_bot(cancellation, &mut task).await;

    let cards = cards(&app, &telegram, app.fixture.assignment.title().as_str());
    assert_eq!(cards.len(), 2, "{cards:#?}");
    assert!(cards[1].contains(texts::submission_status(
        hw_bot::domain::SubmissionStatus::Accepted
    )));
    let texts = telegram.texts(app.teacher());
    let queue_left = texts::queue_left(Some(1));
    let queue_left = queue_left.trim_end_matches(|character: char| character.is_ascii_digit());
    assert!(
        texts.iter().all(|text| !text.starts_with(queue_left)),
        "{texts:#?}"
    );
    assert!(!texts.contains(&texts::REVIEW_QUEUE_DONE.to_owned()));
}

async fn closed_work_with_a_pending_makeup(app: &TestApp) -> (Assignment, Uuid) {
    let now = Utc::now();
    let work = assignment_of(&app.fixture.course, &app.fixture.teacher)
        .title("Closed")
        .created_at(now - Duration::days(60))
        .deadline_at(now - Duration::days(40))
        .scored(10)
        .makeup_credit(6)
        .published()
        .build();
    insert_assignment(&app.pool, &work).await;
    let regular = submission_of(&work, &app.fixture.student)
        .submitted_at(now - Duration::days(41))
        .build();
    db::submissions::insert(&app.pool, &regular).await.unwrap();
    app.review_with_score(
        regular.id().as_uuid(),
        app.teacher(),
        "accept",
        out_of(4, 10),
        "Принято",
    )
    .await
    .ok();
    app.enable_makeup(3).await;
    let makeup = submit(app, &work, "pull/makeup").await;
    (work, makeup)
}

#[tokio::test]
async fn rejecting_a_makeup_from_the_card_sends_the_makeup_followup_and_then_the_card() {
    let app = TestApp::start().await;
    let (work, makeup) = closed_work_with_a_pending_makeup(&app).await;
    let telegram = TelegramScenario::new().await;
    let (cancellation, mut task) = start_bot(&app, &telegram.server);
    open_student_work(&app, &telegram, work.id().as_uuid(), student(&app)).await;
    telegram
        .click_button(
            app.teacher(),
            &cb(callbacks::REVIEW_FROM_HISTORY_PREFIX, makeup),
        )
        .await;

    decide_by_rejecting(&app, &telegram, makeup).await;
    stop_bot(cancellation, &mut task).await;

    let texts = telegram.texts(app.teacher());
    let prefix = card_prefix(&app, "Closed");
    let followup = texts
        .iter()
        .position(|text| text.starts_with(texts::MAKEUP_QUEUE_DONE))
        .unwrap_or_else(|| panic!("{texts:#?}"));
    let fresh = texts
        .iter()
        .rposition(|text| text.starts_with(&prefix))
        .unwrap();
    assert!(followup < fresh, "{texts:#?}");
}

#[tokio::test]
async fn the_assignments_of_a_student_include_pass_fail_ones() {
    let app = TestApp::start().await;
    let scored = wall_clock_assignment(&app.fixture.course, &app.fixture.teacher)
        .title("Scored lab")
        .scored(10)
        .published()
        .build();
    insert_assignment(&app.pool, &scored).await;
    let telegram = TelegramScenario::new().await;
    let (cancellation, mut task) = start_bot(&app, &telegram.server);
    open_fixture_student_grades(&app, &telegram).await;

    telegram
        .click_button(app.teacher(), &student_assignments_callback(&app))
        .await;
    stop_bot(cancellation, &mut task).await;

    let grades_header = student_card_header(app.fixture.student.display_name().as_str());
    let card = telegram
        .texts(app.teacher())
        .into_iter()
        .find(|text| text.starts_with(&grades_header))
        .expect("the grades card was sent");
    assert!(card.contains("Scored lab"), "{card}");
    assert!(
        !card.contains(app.fixture.assignment.title().as_str()),
        "{card}"
    );
    let header = texts::student_assignments_header(app.fixture.student.display_name().as_str());
    let list = telegram
        .texts(app.teacher())
        .into_iter()
        .find(|text| text.starts_with(&header))
        .expect("the assignments of the student are listed");
    assert!(list.contains("Scored lab"), "{list}");
    assert!(
        list.contains(app.fixture.assignment.title().as_str()),
        "{list}"
    );
}

fn student_assignments_callback(app: &TestApp) -> String {
    format!(
        "{}:0",
        pair(
            &format!("{}w:", callbacks::PAGE_PREFIX),
            app.course(),
            student(app)
        )
    )
}

#[tokio::test]
async fn an_assignment_of_the_list_opens_the_work_card() {
    let app = TestApp::start().await;
    let telegram = TelegramScenario::new().await;
    let (cancellation, mut task) = start_bot(&app, &telegram.server);
    open_fixture_student_grades(&app, &telegram).await;
    telegram
        .click_button(app.teacher(), &student_assignments_callback(&app))
        .await;

    telegram
        .click_button(
            app.teacher(),
            &work_callback(app.assignment(), student(&app)),
        )
        .await;
    stop_bot(cancellation, &mut task).await;

    assert_eq!(
        cards(&app, &telegram, app.fixture.assignment.title().as_str()).len(),
        1
    );
}

#[tokio::test]
async fn the_back_button_of_the_list_returns_to_the_grades_card() {
    let app = TestApp::start().await;
    let telegram = TelegramScenario::new().await;
    let (cancellation, mut task) = start_bot(&app, &telegram.server);
    open_fixture_student_grades(&app, &telegram).await;
    telegram
        .click_button(app.teacher(), &student_assignments_callback(&app))
        .await;
    let back = telegram
        .button_with_text(app.teacher(), texts::BUTTON_BACK_TO_GRADES)
        .await;

    telegram.click(app.teacher(), &back);
    telegram.flush(app.teacher()).await;
    stop_bot(cancellation, &mut task).await;

    let header = student_card_header(app.fixture.student.display_name().as_str());
    let cards = telegram
        .texts(app.teacher())
        .into_iter()
        .filter(|text| text.starts_with(&header))
        .count();
    assert_eq!(cards, 2);
}

#[tokio::test]
async fn the_teacher_help_names_both_ways_to_the_work_card() {
    let app = TestApp::start().await;
    let telegram = TelegramScenario::new().await;
    let (cancellation, mut task) = start_bot(&app, &telegram.server);

    telegram.flush(app.teacher()).await;
    stop_bot(cancellation, &mut task).await;

    let help = telegram.texts(app.teacher()).concat();
    for label in [
        texts::BUTTON_STUDENT_WORKS,
        texts::BUTTON_STUDENT_ASSIGNMENTS,
        texts::BUTTON_GRANT_ATTEMPTS,
    ] {
        assert!(help.contains(label), "{label}: {help}");
    }
}
