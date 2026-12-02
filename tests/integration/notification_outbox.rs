use std::time::Duration as StdDuration;

use chrono::{Duration, Utc};
use hw_bot::db;
use hw_bot::domain::{DeductedFrom, SubmissionKind};
use serde_json::json;
use uuid::Uuid;

use crate::harness::{TestApp, out_of, submission_id};

async fn claim(app: &TestApp) -> db::notifications::ClaimedReviewNotification {
    let now = Utc::now();

    db::notifications::claim_next(&app.pool, now, Uuid::new_v4(), now + Duration::seconds(10))
        .await
        .expect("claim notification")
        .expect("notification exists")
}

#[tokio::test]
async fn expired_notification_lease_can_be_reclaimed() {
    let app = TestApp::start().await;
    let submission = app.queued_submission(app.student(), "pull/1").await;
    app.review(submission, app.teacher(), "accept", "good")
        .await
        .ok();
    let now = Utc::now();
    let first_token = Uuid::new_v4();

    let first =
        db::notifications::claim_next(&app.pool, now, first_token, now + Duration::seconds(10))
            .await
            .expect("claim notification")
            .expect("notification exists");

    assert!(
        db::notifications::claim_next(
            &app.pool,
            now + Duration::seconds(5),
            Uuid::new_v4(),
            now + Duration::seconds(15),
        )
        .await
        .expect("try claim leased notification")
        .is_none()
    );

    let second_token = Uuid::new_v4();
    let reclaimed = db::notifications::claim_next(
        &app.pool,
        now + Duration::seconds(11),
        second_token,
        now + Duration::seconds(21),
    )
    .await
    .expect("reclaim notification")
    .expect("expired notification exists");

    assert_eq!(reclaimed.id, first.id);
    assert_eq!(reclaimed.attempt_count, 2);
    assert!(matches!(
        db::notifications::mark_delivered(&app.pool, first.id, first_token, Utc::now()).await,
        Err(db::DbError::Conflict { .. })
    ));
    db::notifications::mark_delivered(&app.pool, first.id, second_token, Utc::now())
        .await
        .expect("current acknowledgement succeeds");
}

#[tokio::test]
async fn notifications_are_claimed_in_the_order_they_were_enqueued() {
    let app = TestApp::start().await;
    let second_student = app.add_student("Second student").await;
    let first = app.queued_submission(app.student(), "pull/1").await;
    let second = app
        .queued_submission(second_student.telegram_user_id().as_i64(), "pull/2")
        .await;
    app.review(first, app.teacher(), "accept", "good")
        .await
        .ok();
    app.review(second, app.teacher(), "reject", "fix it")
        .await
        .ok();
    let now = Utc::now();
    let mut claimed = Vec::new();

    for _ in 0..2 {
        let notification = db::notifications::claim_next(
            &app.pool,
            now,
            Uuid::new_v4(),
            now + Duration::seconds(10),
        )
        .await
        .expect("claim notification")
        .expect("a notification is ready");
        claimed.push(notification.submission_id.as_uuid());
    }

    assert_eq!(claimed, [first, second]);
}

#[tokio::test]
async fn a_worker_skips_a_notification_locked_by_another_worker() {
    let app = TestApp::start().await;
    let second_student = app.add_student("Second student").await;
    let first_submission = app.queued_submission(app.student(), "pull/1").await;
    let second_submission = app
        .queued_submission(second_student.telegram_user_id().as_i64(), "pull/2")
        .await;
    app.review(first_submission, app.teacher(), "accept", "good")
        .await
        .ok();
    app.review(second_submission, app.teacher(), "reject", "fix it")
        .await
        .ok();
    let mut other_worker = app.pool.begin().await.expect("begin another worker");
    let locked: Uuid = sqlx::query_scalar(
        "select id from review_notification_outbox
         order by available_at, created_at, id
         limit 1
         for update",
    )
    .fetch_one(&mut *other_worker)
    .await
    .expect("lock the head of the outbox");
    let now = Utc::now();

    let claimed = tokio::time::timeout(
        StdDuration::from_secs(5),
        db::notifications::claim_next(&app.pool, now, Uuid::new_v4(), now + Duration::seconds(10)),
    )
    .await
    .expect("a locked notification is skipped, not waited for")
    .expect("claim notification")
    .expect("the unlocked notification is claimed");

    assert_ne!(claimed.id, locked);
    other_worker.rollback().await.expect("release the lock");
}

#[tokio::test]
async fn a_claimed_notification_names_the_scale_and_deduction_in_force_at_review() {
    let app = TestApp::start().await;
    let assignment = app
        .add_late_assignment("To total", 10, 4, DeductedFrom::CourseTotal)
        .await;
    let submission = submission_id(
        &app.submit(assignment.id().as_uuid(), app.student(), "pull/1")
            .await
            .created(),
    );
    app.review_with_score(submission, app.teacher(), "accept", out_of(8, 10), "Ок")
        .await
        .ok();
    let changed = app
        .post_as(
            &format!("/assignments/{}/grading", assignment.id().as_uuid()),
            app.teacher(),
            json!({
                "max_score": 20, "late_period_days": 7, "late_penalty_per_period": 1, "late_max_periods": 4,
                "late_deducted_from": "work_score",
            }),
        )
        .await
        .ok();
    assert_eq!(
        (&changed["max_score"], &changed["late_deducted_from"]),
        (&json!(20), &json!("work_score"))
    );

    let notification = claim(&app).await;

    let grade = notification
        .grade
        .expect("a scored review is notified with its grade");
    assert_eq!(grade.max_score(), 10);
    assert_eq!(grade.deducted_from(), Some(DeductedFrom::CourseTotal));
    assert_eq!((grade.work_score(), grade.course_total_penalty()), (8, 4));
}

#[tokio::test]
async fn a_claimed_notification_names_the_kind_of_the_reviewed_submission() {
    let app = TestApp::start().await;
    let closed = app.add_closed_assignment("Closed", 10, 6).await;
    app.enable_makeup(3).await;
    let makeup = submission_id(
        &app.submit(closed.id().as_uuid(), app.student(), "pull/makeup")
            .await
            .created(),
    );
    app.review(makeup, app.teacher(), "accept", "Досдано")
        .await
        .ok();

    let notification = claim(&app).await;

    assert_eq!(notification.kind, SubmissionKind::Makeup);
    let grade = notification.grade.expect("a credited makeup has a grade");
    assert_eq!((grade.work_score(), grade.max_score()), (6, 10));
    assert_eq!(grade.late(), None);
}

#[tokio::test]
async fn a_claimed_notification_names_the_colleague_who_reviewed_it() {
    let app = TestApp::start().await;
    let colleague = app.add_course_teacher("Colleague").await;
    let submission = app.queued_submission(app.student(), "pull/1").await;
    app.review(
        submission,
        colleague.telegram_user_id().as_i64(),
        "accept",
        "good",
    )
    .await
    .ok();

    let notification = claim(&app).await;

    assert_eq!(notification.reviewer_name, "Colleague");
}

#[tokio::test]
async fn a_reviewer_removed_from_the_course_is_still_named_in_the_notification() {
    let app = TestApp::start().await;
    let colleague = app.add_course_teacher("Colleague").await;
    let submission = app.queued_submission(app.student(), "pull/1").await;
    app.review(
        submission,
        colleague.telegram_user_id().as_i64(),
        "reject",
        "fix it",
    )
    .await
    .ok();
    app.remove_course_teacher(&colleague).await;

    let notification = claim(&app).await;

    assert_eq!(notification.reviewer_name, "Colleague");
}
