use chrono::{DateTime, Duration, Utc};
use hw_bot::app::{
    Actor, AppError, AppResult, ChangeTerms, ErrorCode, GrantExtraAttempts, StudentAssignments,
    StudentWork, TeacherAttempt,
};
use hw_bot::db;
use hw_bot::domain::{
    Assignment, DeductedFrom, DomainError, Grading, MakeupTerms, SubmissionId, SubmissionKind,
    SubmissionStatus, User,
};
use hw_bot::pagination::PageRequest;
use hw_bot::test_support::{assignment as assignment_of, submission as submission_of};
use uuid::Uuid;

use crate::harness::{TestApp, insert_assignment, out_of, submission_id, wall_clock_assignment};

async fn read_work(
    app: &TestApp,
    actor: Actor,
    assignment: &Assignment,
    student: &User,
    page: u32,
) -> AppResult<StudentWork> {
    app.application
        .assignments
        .student_work(
            actor,
            assignment.id(),
            student.id(),
            PageRequest::new(page),
            Utc::now(),
        )
        .await
}

async fn work_page(app: &TestApp, assignment: &Assignment, page: u32) -> StudentWork {
    read_work(
        app,
        app.teacher_actor(),
        assignment,
        &app.fixture.student,
        page,
    )
    .await
    .expect("read the student work")
}

async fn work(app: &TestApp, assignment: &Assignment) -> StudentWork {
    work_page(app, assignment, 0).await
}

async fn attempt(app: &TestApp, actor: Actor, submission: Uuid) -> AppResult<TeacherAttempt> {
    app.application
        .assignments
        .submission_for_teacher(actor, SubmissionId::from_uuid(submission))
        .await
}

async fn submit(app: &TestApp, assignment: &Assignment, content: &str) -> Uuid {
    submission_id(
        &app.submit(assignment.id().as_uuid(), app.student(), content)
            .await
            .created(),
    )
}

async fn reject_by(app: &TestApp, submission: Uuid, reviewer: &User, comment: &str) {
    app.review(
        submission,
        reviewer.telegram_user_id().as_i64(),
        "reject",
        comment,
    )
    .await
    .ok();
}

async fn accept(app: &TestApp, submission: Uuid) {
    app.review(submission, app.teacher(), "accept", "Зачтено")
        .await
        .ok();
}

fn numbers(work: &StudentWork) -> Vec<u16> {
    work.submissions
        .items
        .iter()
        .map(|row| row.attempt_number)
        .collect()
}

fn marked(work: &StudentWork) -> Vec<(u16, SubmissionKind)> {
    work.submissions
        .items
        .iter()
        .filter(|row| row.counted)
        .map(|row| (row.attempt_number, row.kind))
        .collect()
}

async fn closed_work(
    app: &TestApp,
    score: u16,
    credit: u16,
    late: Option<(u16, DeductedFrom)>,
) -> Assignment {
    let now = Utc::now();
    let mut builder = assignment_of(&app.fixture.course, &app.fixture.teacher)
        .title("Closed")
        .created_at(now - Duration::days(60))
        .deadline_at(now - Duration::days(40))
        .scored(10);
    let mut submitted_at = now - Duration::days(41);
    if let Some((penalty, deducted_from)) = late {
        builder = builder.late_policy(7, penalty, 2, deducted_from);
        submitted_at = now - Duration::days(40) + Duration::hours(1);
    }
    let work = builder.makeup_credit(credit).published().build();
    insert_assignment(&app.pool, &work).await;
    let regular = submission_of(&work, &app.fixture.student)
        .submitted_at(submitted_at)
        .build();
    db::submissions::insert(&app.pool, &regular).await.unwrap();
    app.review_with_score(
        regular.id().as_uuid(),
        app.teacher(),
        "accept",
        out_of(score, 10),
        "Принято",
    )
    .await
    .ok();

    work
}

async fn lower_makeup_credit(app: &TestApp, work: &Assignment, credit: u16) {
    let stored = db::assignments::find_versioned_by_id(&app.pool, work.id())
        .await
        .unwrap()
        .unwrap();
    app.application
        .assignments
        .change_terms(ChangeTerms {
            assignment_id: work.id(),
            actor: app.teacher_actor(),
            deadline_at: work.deadline_at(),
            late_policy: work.late_policy(),
            makeup: Some(MakeupTerms::scored(credit, work.grading()).unwrap()),
            expected_revision: stored.revision,
        })
        .await
        .unwrap();
}

async fn move_deadline(app: &TestApp, assignment: &Assignment, deadline_at: DateTime<Utc>) {
    app.change_deadline(assignment.id().as_uuid(), app.teacher(), deadline_at)
        .await
        .ok();
}

#[tokio::test]
async fn every_status_is_listed_from_the_latest_submission() {
    let app = TestApp::start().await;
    let grading = Grading::scored(10).unwrap();
    let assignment = app
        .add_makeup_assignment(
            "Work",
            grading,
            MakeupTerms::scored(6, grading).unwrap(),
            Utc::now() + Duration::days(1),
        )
        .await;
    let rejected = submit(&app, &assignment, "pull/1").await;
    reject_by(&app, rejected, &app.fixture.teacher, "Переделать").await;
    let withdrawn = submit(&app, &assignment, "pull/2").await;
    app.withdraw(withdrawn).await;
    let accepted = submit(&app, &assignment, "pull/3").await;
    app.review_with_score(accepted, app.teacher(), "accept", out_of(4, 10), "Ок")
        .await
        .ok();
    move_deadline(&app, &assignment, Utc::now() - Duration::minutes(1)).await;
    app.enable_makeup(1).await;
    submit(&app, &assignment, "pull/4").await;

    let work = work(&app, &assignment).await;

    let rows: Vec<_> = work
        .submissions
        .items
        .iter()
        .map(|row| (row.attempt_number, row.kind, row.status))
        .collect();
    assert_eq!(
        rows,
        [
            (4, SubmissionKind::Makeup, SubmissionStatus::PendingReview),
            (3, SubmissionKind::Regular, SubmissionStatus::Accepted),
            (2, SubmissionKind::Regular, SubmissionStatus::Withdrawn),
            (1, SubmissionKind::Regular, SubmissionStatus::Rejected),
        ]
    );
}

#[tokio::test]
async fn a_student_without_submissions_has_an_empty_history_and_no_progress_row() {
    let app = TestApp::start().await;

    let work = work(&app, &app.fixture.assignment).await;

    assert!(work.submissions.items.is_empty());
    assert_eq!(work.history.used_attempts(), 0);
    assert_eq!(work.history.submission_count(), 0);
    let progress_rows: i64 = sqlx::query_scalar(
        "select count(*) from student_assignment_progress where assignment_id = $1 and student_id = $2",
    )
    .bind(app.fixture.assignment.id().as_uuid())
    .bind(app.fixture.student.id().as_uuid())
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(progress_rows, 0);
}

#[tokio::test]
async fn a_student_of_a_group_without_the_assignment_is_refused_like_a_grant() {
    let app = TestApp::start().await;
    let second = app.add_group_to_course(&app.fixture.course).await;
    let course = app.reload_course(&app.fixture.course).await;
    let only_second = wall_clock_assignment(&course, &app.fixture.teacher)
        .groups([&second])
        .published()
        .build();
    insert_assignment(&app.pool, &only_second).await;

    let read = read_work(
        &app,
        app.teacher_actor(),
        &only_second,
        &app.fixture.student,
        0,
    )
    .await
    .unwrap_err();
    let granted = app
        .application
        .assignments
        .grant_extra_attempts(GrantExtraAttempts {
            assignment_id: only_second.id(),
            student_id: app.fixture.student.id(),
            actor: app.teacher_actor(),
            amount: 1,
        })
        .await
        .unwrap_err();
    let asked = app
        .application
        .assignments
        .ensure_attempt_grant(
            app.teacher_actor(),
            only_second.id(),
            app.fixture.student.id(),
        )
        .await
        .unwrap_err();

    for error in [read, granted, asked] {
        assert!(
            matches!(
                error,
                AppError::Domain(DomainError::StudentDoesNotBelongToAssignmentGroup)
            ),
            "{error:?}"
        );
    }
}

#[tokio::test]
async fn a_teacher_of_another_course_is_denied_the_history() {
    let app = TestApp::start().await;
    let outsider = app.add_outsider_teacher("Outsider").await;

    let error = read_work(
        &app,
        Actor::new(outsider.id()),
        &app.fixture.assignment,
        &app.fixture.student,
        0,
    )
    .await
    .unwrap_err();

    assert_eq!(error.code(), ErrorCode::PermissionDenied);
}

#[tokio::test]
async fn a_closed_course_returns_the_whole_history() {
    let app = TestApp::start().await;
    let assignment = &app.fixture.assignment;
    let first = submit(&app, assignment, "pull/1").await;
    reject_by(&app, first, &app.fixture.teacher, "Переделать").await;
    submit(&app, assignment, "pull/2").await;
    app.archive_assignment(assignment.id().as_uuid(), app.teacher())
        .await
        .ok();
    app.mark_course_closed(&app.fixture.course).await;

    let work = work(&app, assignment).await;

    assert_eq!(numbers(&work), [2, 1]);
}

#[tokio::test]
async fn a_colleague_is_named_as_the_reviewer() {
    let app = TestApp::start().await;
    let colleague = app.add_course_teacher("Colleague").await;
    let submission = submit(&app, &app.fixture.assignment, "pull/1").await;
    reject_by(&app, submission, &colleague, "Переделать").await;

    let work = work(&app, &app.fixture.assignment).await;

    assert_eq!(
        work.submissions.items[0].reviewer_name.as_deref(),
        Some("Colleague")
    );
}

#[tokio::test]
async fn a_reviewer_removed_from_the_course_is_still_named() {
    let app = TestApp::start().await;
    let colleague = app.add_course_teacher("Colleague").await;
    let submission = submit(&app, &app.fixture.assignment, "pull/1").await;
    reject_by(&app, submission, &colleague, "Переделать").await;
    app.remove_course_teacher(&colleague).await;

    let work = work(&app, &app.fixture.assignment).await;

    assert_eq!(
        work.submissions.items[0].reviewer_name.as_deref(),
        Some("Colleague")
    );
}

#[tokio::test]
async fn a_withdrawn_submission_is_listed_with_its_moment_and_without_a_review() {
    let app = TestApp::start().await;
    let submission = submit(&app, &app.fixture.assignment, "pull/secret").await;
    app.withdraw(submission).await;

    let work = work(&app, &app.fixture.assignment).await;

    let row = &work.submissions.items[0];
    assert_eq!(row.status, SubmissionStatus::Withdrawn);
    assert!(row.withdrawn_at.is_some());
    assert_eq!(
        (
            row.grade,
            row.reviewer_name.as_deref(),
            row.review_comment.as_deref()
        ),
        (None, None, None)
    );
}

#[tokio::test]
async fn the_text_of_a_withdrawn_submission_is_refused() {
    let app = TestApp::start().await;
    let submission = submit(&app, &app.fixture.assignment, "pull/secret").await;
    app.withdraw(submission).await;

    let error = attempt(&app, app.teacher_actor(), submission)
        .await
        .unwrap_err();

    assert_eq!(error.code(), ErrorCode::SubmissionAlreadyWithdrawn);
}

#[tokio::test]
async fn a_rejected_submission_is_read_with_its_comment() {
    let app = TestApp::start().await;
    let submission = submit(&app, &app.fixture.assignment, "pull/rejected").await;
    reject_by(&app, submission, &app.fixture.teacher, "Нет тестов").await;

    let attempt = attempt(&app, app.teacher_actor(), submission)
        .await
        .unwrap();

    assert_eq!(attempt.submission.content().as_str(), "pull/rejected");
    assert_eq!(
        attempt
            .submission
            .review_comment()
            .map(|comment| comment.as_str()),
        Some("Нет тестов")
    );
    assert_eq!(
        attempt.student_name,
        app.fixture.student.display_name().as_str()
    );
}

#[tokio::test]
async fn a_submission_read_by_id_names_the_colleague_who_reviewed_it() {
    let app = TestApp::start().await;
    let colleague = app.add_course_teacher("Colleague").await;
    let submission = submit(&app, &app.fixture.assignment, "pull/1").await;
    reject_by(&app, submission, &colleague, "Переделать").await;

    let attempt = attempt(&app, app.teacher_actor(), submission)
        .await
        .unwrap();

    assert_eq!(attempt.reviewer_name.as_deref(), Some("Colleague"));
}

#[tokio::test]
async fn a_submission_of_another_course_is_denied() {
    let app = TestApp::start().await;
    let outsider = app.add_outsider_teacher("Outsider").await;
    let submission = submit(&app, &app.fixture.assignment, "pull/1").await;

    let error = attempt(&app, Actor::new(outsider.id()), submission)
        .await
        .unwrap_err();

    assert_eq!(error.code(), ErrorCode::PermissionDenied);
}

#[tokio::test]
async fn a_single_acceptance_is_not_marked() {
    let app = TestApp::start().await;
    let submission = submit(&app, &app.fixture.assignment, "pull/1").await;
    accept(&app, submission).await;

    let work = work(&app, &app.fixture.assignment).await;

    assert_eq!(marked(&work), []);
}

#[tokio::test]
async fn a_makeup_above_a_work_with_a_course_total_penalty_is_marked() {
    let app = TestApp::start().await;
    let closed = closed_work(&app, 4, 6, Some((3, DeductedFrom::CourseTotal))).await;
    app.enable_makeup(1).await;
    let makeup = submit(&app, &closed, "pull/makeup").await;
    accept(&app, makeup).await;

    let work = work(&app, &closed).await;

    let regular = work.submissions.items[1].grade.expect("a scored work");
    assert_eq!(
        (regular.work_score(), regular.course_total_penalty()),
        (4, 3)
    );
    assert_eq!(marked(&work), [(2, SubmissionKind::Makeup)]);
}

#[tokio::test]
async fn an_equal_makeup_leaves_the_regular_work_marked() {
    let app = TestApp::start().await;
    let closed = closed_work(&app, 5, 6, None).await;
    app.enable_makeup(1).await;
    let makeup = submit(&app, &closed, "pull/makeup").await;
    lower_makeup_credit(&app, &closed, 5).await;
    accept(&app, makeup).await;

    let work = work(&app, &closed).await;

    assert_eq!(marked(&work), [(1, SubmissionKind::Regular)]);
}

#[tokio::test]
async fn the_marked_submission_is_marked_only_on_its_own_page() {
    let app = TestApp::start().await;
    let closed = closed_work(&app, 5, 6, None).await;
    app.enable_makeup(11).await;
    for _ in 0..10 {
        let makeup = submit(&app, &closed, "pull/makeup").await;
        reject_by(&app, makeup, &app.fixture.teacher, "Переделать").await;
    }
    let last = submit(&app, &closed, "pull/makeup").await;
    lower_makeup_credit(&app, &closed, 4).await;
    accept(&app, last).await;

    let first_page = work_page(&app, &closed, 0).await;
    let second_page = work_page(&app, &closed, 1).await;

    assert_eq!(numbers(&first_page)[0], 12);
    assert_eq!(marked(&first_page), []);
    assert_eq!(numbers(&second_page), [2, 1]);
    assert_eq!(marked(&second_page), [(1, SubmissionKind::Regular)]);
}

async fn student_assignments(
    app: &TestApp,
    student: &User,
    page: u32,
) -> AppResult<StudentAssignments> {
    app.application
        .courses
        .student_assignments(
            app.teacher_actor(),
            app.fixture.course.id(),
            student.id(),
            PageRequest::new(page),
        )
        .await
}

fn titles(assignments: &StudentAssignments) -> Vec<&str> {
    assignments
        .assignments
        .items
        .iter()
        .map(|state| state.assignment.title().as_str())
        .collect()
}

#[tokio::test]
async fn pass_fail_and_archived_assignments_are_listed_by_deadline() {
    let app = TestApp::start().await;
    let now = Utc::now();
    let scored = wall_clock_assignment(&app.fixture.course, &app.fixture.teacher)
        .title("Scored")
        .deadline_at(now + Duration::days(10))
        .scored(10)
        .published()
        .build();
    insert_assignment(&app.pool, &scored).await;
    let archived = wall_clock_assignment(&app.fixture.course, &app.fixture.teacher)
        .title("Archived")
        .deadline_at(now + Duration::days(5))
        .published()
        .build();
    insert_assignment(&app.pool, &archived).await;
    app.archive_assignment(archived.id().as_uuid(), app.teacher())
        .await
        .ok();

    let assignments = student_assignments(&app, &app.fixture.student, 0)
        .await
        .unwrap();

    assert_eq!(
        titles(&assignments),
        [
            "Archived",
            "Scored",
            app.fixture.assignment.title().as_str()
        ]
    );
    assert!(!app.fixture.assignment.grading().is_scored());
}

#[tokio::test]
async fn drafts_and_assignments_of_another_group_are_not_listed() {
    let app = TestApp::start().await;
    app.add_draft_assignment().await;
    let second = app.add_group_to_course(&app.fixture.course).await;
    let course = app.reload_course(&app.fixture.course).await;
    let only_second = wall_clock_assignment(&course, &app.fixture.teacher)
        .title("Second only")
        .groups([&second])
        .published()
        .build();
    insert_assignment(&app.pool, &only_second).await;

    let assignments = student_assignments(&app, &app.fixture.student, 0)
        .await
        .unwrap();

    assert_eq!(
        titles(&assignments),
        [app.fixture.assignment.title().as_str()]
    );
}

#[tokio::test]
async fn each_assignment_carries_the_submission_state_of_the_student() {
    let app = TestApp::start().await;
    let first = submit(&app, &app.fixture.assignment, "pull/1").await;
    reject_by(&app, first, &app.fixture.teacher, "Переделать").await;
    submit(&app, &app.fixture.assignment, "pull/2").await;

    let assignments = student_assignments(&app, &app.fixture.student, 0)
        .await
        .unwrap();

    let history = assignments.assignments.items[0].history;
    assert_eq!(history.submission_count(), 2);
    assert!(history.has_pending_submission());
    assert!(!history.has_accepted_submission());
}

#[tokio::test]
async fn a_student_not_enrolled_is_refused_like_the_grades_card() {
    let app = TestApp::start().await;
    let unenrolled = app.add_unenrolled_student("Not enrolled").await;

    let listed = student_assignments(&app, &unenrolled, 0).await.unwrap_err();
    let card = app
        .application
        .courses
        .student_grades_card(
            app.teacher_actor(),
            app.fixture.course.id(),
            unenrolled.id(),
            PageRequest::new(0),
            Utc::now(),
        )
        .await
        .unwrap_err();

    assert_eq!(listed.code(), ErrorCode::NotFound);
    assert_eq!(listed.code(), card.code());
}
