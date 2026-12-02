use hw_bot::app::{AssignmentSubmissionHistory, StudentAssignmentDetails};
use hw_bot::pagination::PageRequest;

use crate::harness::TestApp;

async fn history(app: &TestApp) -> AssignmentSubmissionHistory {
    app.application
        .assignments
        .submission_history(
            app.student_actor(),
            app.fixture.assignment.id(),
            PageRequest::default(),
        )
        .await
        .expect("read the student history")
}

async fn card(app: &TestApp) -> StudentAssignmentDetails {
    app.application
        .assignments
        .find_for_student(app.student_actor(), app.fixture.assignment.id())
        .await
        .expect("read the assignment card")
}

#[tokio::test]
async fn the_history_names_the_colleague_who_rejected_a_submission() {
    let app = TestApp::start().await;
    let colleague = app.add_course_teacher("Colleague").await;
    let submission = app.queued_submission(app.student(), "pull/1").await;
    app.review(
        submission,
        colleague.telegram_user_id().as_i64(),
        "reject",
        "Переделать",
    )
    .await
    .ok();

    let history = history(&app).await;

    assert_eq!(
        history.submissions.items[0].reviewer_name.as_deref(),
        Some("Colleague")
    );
}

#[tokio::test]
async fn the_card_names_the_reviewer_of_the_latest_submission() {
    let app = TestApp::start().await;
    let submission = app.queued_submission(app.student(), "pull/1").await;
    app.review(submission, app.teacher(), "accept", "Зачтено")
        .await
        .ok();

    let card = card(&app).await;

    let latest = card
        .latest_submission
        .expect("the card shows the submission");
    assert_eq!(
        latest.reviewer_name.as_deref(),
        Some(app.fixture.teacher.display_name().as_str())
    );
}

#[tokio::test]
async fn submissions_without_a_decision_name_no_reviewer() {
    let app = TestApp::start().await;
    let withdrawn = app.queued_submission(app.student(), "pull/1").await;
    app.withdraw(withdrawn).await;
    app.queued_submission(app.student(), "pull/2").await;

    let history = history(&app).await;
    let card = card(&app).await;

    let reviewers: Vec<_> = history
        .submissions
        .items
        .iter()
        .map(|item| item.reviewer_name.as_deref())
        .collect();
    assert_eq!(reviewers, [None, None]);
    let latest = card
        .latest_submission
        .expect("the card shows the submission");
    assert_eq!(latest.reviewer_name, None);
}
