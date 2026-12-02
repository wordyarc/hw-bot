use std::collections::{BTreeSet, HashMap};

use chrono::{DateTime, Utc};
use sqlx::{PgConnection, PgExecutor, PgPool};

use crate::app::access::{
    ManagedAssignment, load_managed_assignment, load_managed_assignment_on, load_managed_course,
    load_managed_course_details, load_managed_course_on, load_student,
};
use crate::app::{Actor, AppError, AppResult, OpenedFile, Required};
use crate::db;
use crate::domain::{
    Assignment, AssignmentId, AssignmentStatus, DomainError, DomainResult, Grading, LatePolicy,
    MakeupOffer, MakeupPool, MakeupTerms, NewAssignment, Participation, StudentAssignmentProgress,
    StudentGroupId, Subject, Submission, SubmissionHistory, SubmissionId, SubmissionKind,
    SubmissionStart, SubmissionStatus, TeachingCourse, TeachingCourseId, User, UserId, counted,
};
use crate::pagination::{Page, PageRequest};
use crate::read_models::{
    AssignmentStudentSummary, StudentWork, StudentWorkRow, SubmissionWithReviewer, TeacherAttempt,
    TeachingCourseDetails, VersionedAssignment,
};

#[derive(Clone, Debug)]
pub struct CreateAssignment {
    pub teaching_course_id: TeachingCourseId,
    pub actor: Actor,
    pub title: String,
    pub body: String,
    pub student_group_ids: Option<BTreeSet<StudentGroupId>>,
    pub max_attempts: u16,
    pub grading: Grading,
    pub late_policy: Option<LatePolicy>,
    pub makeup: Option<MakeupTerms>,
    pub created_at: DateTime<Utc>,
    pub deadline_at: DateTime<Utc>,
}

#[derive(Clone, Debug)]
pub struct ChangeDeadline {
    pub assignment_id: AssignmentId,
    pub actor: Actor,
    pub deadline_at: DateTime<Utc>,
    pub expected_revision: Option<i64>,
}

#[derive(Clone, Debug)]
pub struct ChangeTerms {
    pub assignment_id: AssignmentId,
    pub actor: Actor,
    pub deadline_at: DateTime<Utc>,
    pub late_policy: Option<LatePolicy>,
    pub makeup: Option<MakeupTerms>,
    pub expected_revision: i64,
}

#[derive(Clone, Debug)]
pub struct ChangeGrading {
    pub assignment_id: AssignmentId,
    pub actor: Actor,
    pub grading: Grading,
    pub late_policy: Option<LatePolicy>,
    pub expected_revision: Option<i64>,
}

#[derive(Clone, Debug)]
pub struct GrantExtraAttempts {
    pub assignment_id: AssignmentId,
    pub student_id: UserId,
    pub actor: Actor,
    pub amount: u16,
}

#[derive(Clone, Debug)]
pub struct StudentAssignment {
    pub assignment: Assignment,
    pub subject: Subject,
    pub history: SubmissionHistory,
    pub makeup_pool: Option<MakeupPool>,
}

impl StudentAssignment {
    pub fn makeup_offer_at(&self, at: DateTime<Utc>) -> Option<MakeupOffer> {
        let pool = self.makeup_pool?;
        self.history
            .makeup_offer_at(&self.assignment, at, pool.course, pool.balance)
    }

    pub fn submission_start(
        &self,
        button: SubmissionKind,
        shown_at: DateTime<Utc>,
        now: DateTime<Utc>,
    ) -> AppResult<SubmissionStart> {
        Ok(self.history.submission_start(
            &self.assignment,
            self.makeup_pool,
            button,
            shown_at,
            now,
        )?)
    }
}

#[derive(Clone, Debug)]
pub struct StudentAssignmentDetails {
    pub assignment: StudentAssignment,
    pub files: Vec<OpenedFile>,
    pub latest_submission: Option<SubmissionWithReviewer>,
}

#[derive(Clone, Debug)]
pub struct TeacherAssignment {
    pub assignment: Assignment,
    pub course: TeachingCourseDetails,
}

#[derive(Clone, Debug)]
pub struct AssignmentStudents {
    pub assignment: Assignment,
    pub students: Page<AssignmentStudentSummary>,
}

#[derive(Clone, Debug)]
pub struct AssignmentSubmissionHistory {
    pub subject_name: String,
    pub assignment_title: String,
    pub submissions: Page<SubmissionWithReviewer>,
}

#[derive(Clone, Debug)]
pub struct AssignmentService {
    pool: PgPool,
}

impl AssignmentService {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn create(&self, command: CreateAssignment) -> AppResult<Assignment> {
        let mut tx = self.pool.begin().await?;

        db::academic::lock_course_for_share(&mut *tx, command.teaching_course_id).await?;
        let (author, teaching_course) = load_managed_course_on(
            &mut tx,
            command.actor,
            command.teaching_course_id,
            "create assignment",
        )
        .await?;

        let assignment = Assignment::new(
            AssignmentId::new(),
            &teaching_course,
            &author,
            NewAssignment {
                title: command.title,
                body: command.body,
                groups: command.student_group_ids,
                max_attempts: command.max_attempts,
                grading: command.grading,
                late_policy: command.late_policy,
                makeup: command.makeup,
                created_at: command.created_at,
                deadline_at: command.deadline_at,
            },
        )?;

        db::assignments::insert(&mut tx, &assignment).await?;

        tx.commit().await?;

        Ok(assignment)
    }

    pub async fn publish(
        &self,
        actor: Actor,
        assignment_id: AssignmentId,
        published_at: DateTime<Utc>,
    ) -> AppResult<Assignment> {
        self.change(actor, assignment_id, None, |assignment, course, actor| {
            assignment.publish(course, actor, published_at)
        })
        .await
    }

    pub async fn archive(
        &self,
        actor: Actor,
        assignment_id: AssignmentId,
    ) -> AppResult<Assignment> {
        self.change(actor, assignment_id, None, Assignment::archive)
            .await
    }

    pub async fn change_deadline(&self, command: ChangeDeadline) -> AppResult<Assignment> {
        self.change(
            command.actor,
            command.assignment_id,
            command.expected_revision,
            |assignment, course, actor| {
                assignment.change_deadline(course, actor, command.deadline_at)
            },
        )
        .await
    }

    pub async fn change_grading(&self, command: ChangeGrading) -> AppResult<Assignment> {
        self.change(
            command.actor,
            command.assignment_id,
            command.expected_revision,
            |assignment, course, actor| {
                assignment.change_grading(course, actor, command.grading, command.late_policy)
            },
        )
        .await
    }

    pub async fn change_terms(&self, command: ChangeTerms) -> AppResult<Assignment> {
        self.change(
            command.actor,
            command.assignment_id,
            Some(command.expected_revision),
            |assignment, course, actor| {
                assignment.change_terms(
                    course,
                    actor,
                    command.deadline_at,
                    command.late_policy,
                    command.makeup,
                )
            },
        )
        .await
    }

    pub async fn grant_extra_attempts(
        &self,
        command: GrantExtraAttempts,
    ) -> AppResult<StudentAssignmentProgress> {
        let mut tx = self.pool.begin().await?;

        let (
            ManagedAssignment {
                actor,
                course,
                stored: VersionedAssignment { assignment, .. },
            },
            student,
            participation,
        ) = load_attempt_recipient_on(
            &mut tx,
            command.actor,
            command.assignment_id,
            command.student_id,
        )
        .await?;

        let extra_attempts =
            db::attempts::lock_or_create(&mut tx, assignment.id(), student.id()).await?;
        let mut progress =
            StudentAssignmentProgress::new(&assignment, &student, participation, extra_attempts)?;

        progress.grant_extra_attempts(&assignment, &course, &actor, command.amount)?;

        db::attempts::update(&mut tx, &progress).await?;
        tx.commit().await?;

        Ok(progress)
    }

    pub async fn ensure_attempt_grant(
        &self,
        actor: Actor,
        assignment_id: AssignmentId,
        student_id: UserId,
    ) -> AppResult<()> {
        let mut connection = self.pool.acquire().await?;
        let (ManagedAssignment { stored, .. }, student, participation) =
            load_attempt_recipient_on(&mut connection, actor, assignment_id, student_id).await?;
        StudentAssignmentProgress::ensure_recipient(&stored.assignment, &student, participation)?;

        Ok(())
    }

    pub async fn list_for_student(
        &self,
        actor: Actor,
        page: PageRequest,
    ) -> AppResult<Page<StudentAssignment>> {
        self.list_cards(actor, page, |student_id| {
            db::assignments::list_published_for_student(&self.pool, student_id, page)
        })
        .await
    }

    pub async fn list_archived_for_student(
        &self,
        actor: Actor,
        page: PageRequest,
    ) -> AppResult<Page<StudentAssignment>> {
        self.list_cards(actor, page, |student_id| {
            db::assignments::list_archived_for_student(&self.pool, student_id, page)
        })
        .await
    }

    async fn list_cards<F>(
        &self,
        actor: Actor,
        page: PageRequest,
        fetch: impl FnOnce(UserId) -> F,
    ) -> AppResult<Page<StudentAssignment>>
    where
        F: Future<Output = db::DbResult<Vec<db::assignments::StudentAssignmentCard>>>,
    {
        let student = self.student(actor).await?;

        let assignments = fetch(student.id()).await?;
        self.with_student_histories(assignments, student.id())
            .await
            .map(|items| Page::from_rows(items, page))
    }

    async fn with_student_histories(
        &self,
        cards: Vec<db::assignments::StudentAssignmentCard>,
        student_id: UserId,
    ) -> AppResult<Vec<StudentAssignment>> {
        let ids: Vec<_> = cards.iter().map(|card| card.assignment.id()).collect();
        let mut courses: Vec<_> = cards
            .iter()
            .map(|card| card.assignment.teaching_course_id())
            .collect();
        courses.sort_unstable();
        courses.dedup();
        let mut histories = db::submissions::load_histories(&self.pool, &ids, student_id).await?;
        let pools = db::makeup::pools_for_student(&self.pool, &courses, student_id).await?;

        Ok(cards
            .into_iter()
            .map(|card| {
                let history = histories.remove(&card.assignment.id()).unwrap_or_default();
                StudentAssignment {
                    makeup_pool: pools.get(&card.assignment.teaching_course_id()).copied(),
                    history,
                    assignment: card.assignment,
                    subject: card.subject,
                }
            })
            .collect())
    }

    pub async fn find_for_student(
        &self,
        actor: Actor,
        assignment_id: AssignmentId,
    ) -> AppResult<StudentAssignmentDetails> {
        let (student, assignment) =
            load_visible_assignment_for_student(&self.pool, actor, assignment_id).await?;

        let latest_submission =
            db::submissions::latest_for_student(&self.pool, assignment.id(), student.id()).await?;
        let latest_submission = with_reviewers(&self.pool, latest_submission.into_iter().collect())
            .await?
            .pop();
        let files = db::files::list_stored_for_assignment(&self.pool, assignment.id())
            .await?
            .into_iter()
            .map(OpenedFile::authorized)
            .collect();

        Ok(StudentAssignmentDetails {
            assignment: load_student_assignment(&self.pool, &student, assignment).await?,
            files,
            latest_submission,
        })
    }

    pub async fn find_for_submission(
        &self,
        actor: Actor,
        assignment_id: AssignmentId,
    ) -> AppResult<StudentAssignment> {
        let (student, assignment) =
            load_visible_assignment_for_student(&self.pool, actor, assignment_id).await?;

        load_student_assignment(&self.pool, &student, assignment).await
    }

    pub async fn find_for_teacher(
        &self,
        actor: Actor,
        assignment_id: AssignmentId,
    ) -> AppResult<TeacherAssignment> {
        let assignment = db::assignments::find_by_id(&self.pool, assignment_id)
            .await?
            .required("assignment")?;
        let course = load_managed_course_details(
            &self.pool,
            actor,
            assignment.teaching_course_id(),
            "view assignment",
        )
        .await?;

        Ok(TeacherAssignment { assignment, course })
    }

    pub async fn submission_history(
        &self,
        actor: Actor,
        assignment_id: AssignmentId,
        page: PageRequest,
    ) -> AppResult<AssignmentSubmissionHistory> {
        let (student, assignment) =
            load_visible_assignment_for_student(&self.pool, actor, assignment_id).await?;
        let subject = db::academic::find_subject(&self.pool, assignment.subject_id())
            .await?
            .required("subject")?
            .subject;
        let submissions =
            db::submissions::list_for_student(&self.pool, assignment.id(), student.id(), page)
                .await?;
        let submissions = Page::from_rows(with_reviewers(&self.pool, submissions).await?, page);
        Ok(AssignmentSubmissionHistory {
            subject_name: subject.name().as_str().to_owned(),
            assignment_title: assignment.title().as_str().to_owned(),
            submissions,
        })
    }

    pub async fn student_work(
        &self,
        actor: Actor,
        assignment_id: AssignmentId,
        student_id: UserId,
        page: PageRequest,
        now: DateTime<Utc>,
    ) -> AppResult<StudentWork> {
        let mut connection = self.pool.acquire().await?;
        let ManagedAssignment {
            course,
            stored: VersionedAssignment { assignment, .. },
            ..
        } = load_managed_assignment_on(&mut connection, actor, assignment_id, "read student work")
            .await?;
        let student = db::users::find_by_id(&mut *connection, student_id)
            .await?
            .required("student")?;
        let participation =
            db::enrollments::participation(&mut *connection, course.id(), student.id()).await?;
        let history =
            db::submissions::load_histories(&mut *connection, &[assignment.id()], student.id())
                .await?
                .remove(&assignment.id())
                .unwrap_or_default();
        StudentAssignmentProgress::new(
            &assignment,
            &student,
            participation,
            history.extra_attempts(),
        )?;

        let submissions = db::submissions::list_for_student(
            &mut *connection,
            assignment.id(),
            student.id(),
            page,
        )
        .await?;
        let submissions = with_reviewers(&mut *connection, submissions).await?;
        let (accepted, pending): (Vec<_>, Vec<_>) =
            db::submissions::accepted_or_pending_for_student(
                &mut *connection,
                assignment.id(),
                student.id(),
            )
            .await?
            .into_iter()
            .partition(|submission| submission.status() == SubmissionStatus::Accepted);
        let counted = match accepted.as_slice() {
            [_, _] => counted(&accepted),
            _ => None,
        };
        let subject = db::academic::find_subject(&mut *connection, assignment.subject_id())
            .await?
            .required("subject")?
            .subject;
        let group = db::academic::find_student_group_by_id(
            &mut *connection,
            student.student_group_id().required("student group")?,
        )
        .await?
        .required("student group")?;
        let makeup_pool =
            super::courses::active_makeup_pool(&mut *connection, course.id(), student.id(), now)
                .await?;

        let rows = submissions
            .into_iter()
            .map(
                |SubmissionWithReviewer {
                     submission,
                     reviewer_name,
                 }| StudentWorkRow {
                    submission_id: submission.id(),
                    attempt_number: submission.attempt_number(),
                    kind: submission.kind(),
                    status: submission.status(),
                    submitted_at: submission.submitted_at(),
                    withdrawn_at: submission.withdrawn_at(),
                    grade: submission.grade(),
                    reviewer_name,
                    review_comment: submission
                        .review_comment()
                        .map(|comment| comment.as_str().to_owned()),
                    counted: counted == Some(submission.id()),
                },
            )
            .collect();

        Ok(StudentWork {
            assignment,
            subject,
            student,
            group_code: group.code().as_str().to_owned(),
            history,
            makeup_pool,
            pending: pending.first().map(Submission::id),
            submissions: Page::from_rows(rows, page),
        })
    }

    pub async fn submission_for_teacher(
        &self,
        actor: Actor,
        submission_id: SubmissionId,
    ) -> AppResult<TeacherAttempt> {
        let mut connection = self.pool.acquire().await?;
        let submission = db::submissions::find_by_id(&mut *connection, submission_id)
            .await?
            .required("submission")?;
        let assignment = load_managed_assignment_on(
            &mut connection,
            actor,
            submission.assignment_id(),
            "read submission",
        )
        .await?
        .stored
        .assignment;
        if submission.status() == SubmissionStatus::Withdrawn {
            return Err(DomainError::SubmissionAlreadyWithdrawn.into());
        }
        let SubmissionWithReviewer {
            submission,
            reviewer_name,
        } = with_reviewer(&mut *connection, submission).await?;
        let student = db::users::find_by_id(&mut *connection, submission.student_id())
            .await?
            .required("student")?;
        let subject = db::academic::find_subject(&mut *connection, assignment.subject_id())
            .await?
            .required("subject")?
            .subject;

        Ok(TeacherAttempt {
            subject,
            assignment,
            student_name: student.display_name().as_str().to_owned(),
            submission,
            reviewer_name,
        })
    }

    pub async fn list_students_for_assignment(
        &self,
        actor: Actor,
        assignment_id: AssignmentId,
        page: PageRequest,
    ) -> AppResult<AssignmentStudents> {
        let assignment =
            load_managed_assignment(&self.pool, actor, assignment_id, "list assignment students")
                .await?
                .stored
                .assignment;
        let students = Page::from_rows(
            db::users::list_students_with_assignment_history(&self.pool, assignment.id(), page)
                .await?,
            page,
        );

        Ok(AssignmentStudents {
            assignment,
            students,
        })
    }

    /// Преподавателю нужны и черновики, и архив; ограничения студенческого списка здесь не действуют.
    pub async fn list_for_course(
        &self,
        actor: Actor,
        teaching_course_id: TeachingCourseId,
        page: PageRequest,
    ) -> AppResult<Page<Assignment>> {
        load_managed_course(
            &self.pool,
            actor,
            teaching_course_id,
            "list course assignments",
        )
        .await?;

        Ok(Page::from_rows(
            db::assignments::list_for_course(&self.pool, teaching_course_id, page).await?,
            page,
        ))
    }

    async fn student(&self, actor: Actor) -> AppResult<User> {
        load_student(&self.pool, actor, "list student assignments").await
    }

    pub async fn find_versioned_for_teacher(
        &self,
        actor: Actor,
        assignment_id: AssignmentId,
    ) -> AppResult<VersionedAssignment> {
        Ok(
            load_managed_assignment(&self.pool, actor, assignment_id, "read assignment")
                .await?
                .stored,
        )
    }

    async fn change<F>(
        &self,
        actor: Actor,
        assignment_id: AssignmentId,
        expected_revision: Option<i64>,
        apply: F,
    ) -> AppResult<Assignment>
    where
        F: FnOnce(&mut Assignment, &TeachingCourse, &User) -> DomainResult<()>,
    {
        let mut tx = self.pool.begin().await?;

        db::academic::lock_course_of_assignment_for_share(&mut *tx, assignment_id).await?;
        let ManagedAssignment {
            actor,
            course: teaching_course,
            stored:
                VersionedAssignment {
                    mut assignment,
                    revision,
                },
        } = load_managed_assignment_on(&mut tx, actor, assignment_id, "change assignment").await?;

        if expected_revision.is_some_and(|expected| expected != revision) {
            return Err(AppError::AssignmentChangedConcurrently);
        }
        apply(&mut assignment, &teaching_course, &actor)?;

        super::on_conflict(
            db::assignments::update(&mut *tx, &assignment, revision).await,
            AppError::AssignmentChangedConcurrently,
        )?;

        tx.commit().await?;

        Ok(assignment)
    }
}

async fn load_attempt_recipient_on(
    connection: &mut PgConnection,
    actor: Actor,
    assignment_id: AssignmentId,
    student_id: UserId,
) -> AppResult<(ManagedAssignment, User, Participation)> {
    let managed = load_managed_assignment_on(
        &mut *connection,
        actor,
        assignment_id,
        "grant extra attempts",
    )
    .await?;
    let student = db::users::find_by_id(&mut *connection, student_id)
        .await?
        .required("student")?;
    let participation =
        db::enrollments::participation(&mut *connection, managed.course.id(), student.id()).await?;

    Ok((managed, student, participation))
}

pub(crate) async fn load_student_assignment(
    pool: &PgPool,
    student: &User,
    assignment: Assignment,
) -> AppResult<StudentAssignment> {
    let history = db::submissions::load_histories(pool, &[assignment.id()], student.id())
        .await?
        .remove(&assignment.id())
        .unwrap_or_default();
    let subject = db::academic::find_subject(pool, assignment.subject_id())
        .await?
        .required("subject")?
        .subject;
    let makeup_pool =
        db::makeup::pool_for_student(pool, assignment.teaching_course_id(), student.id()).await?;

    Ok(StudentAssignment {
        assignment,
        subject,
        history,
        makeup_pool,
    })
}

pub(crate) async fn load_visible_assignment_for_student(
    pool: &PgPool,
    actor: Actor,
    assignment_id: AssignmentId,
) -> AppResult<(User, Assignment)> {
    let student = load_student(pool, actor, "view student assignment").await?;

    let assignment = db::assignments::find_by_id(pool, assignment_id)
        .await?
        .required("assignment")?;

    // Возвращаем 404, чтобы не раскрывать студенту задание, которое никогда не публиковалось.
    if assignment.status() == AssignmentStatus::Draft
        || (assignment.status() == AssignmentStatus::Archived
            && assignment.published_at().is_none())
    {
        return Err(AppError::NotFound {
            resource: "assignment",
        });
    }
    let participation =
        db::enrollments::participation(pool, assignment.teaching_course_id(), student.id()).await?;
    if !assignment.is_issued_to(&student, participation) {
        return Err(DomainError::StudentDoesNotBelongToAssignmentGroup.into());
    }

    Ok((student, assignment))
}

async fn with_reviewers(
    executor: impl PgExecutor<'_>,
    submissions: Vec<Submission>,
) -> AppResult<Vec<SubmissionWithReviewer>> {
    let mut reviewers: Vec<UserId> = submissions
        .iter()
        .filter_map(Submission::reviewed_by)
        .collect();
    reviewers.sort_unstable();
    reviewers.dedup();
    let names = db::users::display_names(executor, &reviewers).await?;

    Ok(submissions
        .into_iter()
        .map(|submission| attach_reviewer(submission, &names))
        .collect())
}

async fn with_reviewer(
    executor: impl PgExecutor<'_>,
    submission: Submission,
) -> AppResult<SubmissionWithReviewer> {
    let names = db::users::display_names(executor, submission.reviewed_by().as_slice()).await?;

    Ok(attach_reviewer(submission, &names))
}

fn attach_reviewer(
    submission: Submission,
    names: &HashMap<UserId, String>,
) -> SubmissionWithReviewer {
    SubmissionWithReviewer {
        reviewer_name: submission
            .reviewed_by()
            .and_then(|reviewer| names.get(&reviewer).cloned()),
        submission,
    }
}
