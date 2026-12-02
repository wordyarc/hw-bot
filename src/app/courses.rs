use chrono::{DateTime, Utc};
use sqlx::{PgConnection, PgExecutor, PgPool};

use crate::app::access::{
    load_course_student, load_managed_course, load_managed_course_details, load_managed_course_on,
};
use crate::app::users::load_actor;
use crate::app::{Actor, AppError, AppResult, Required};
use crate::db;
use crate::domain::{
    Assignment, AssignmentId, AssignmentStatus, CourseMakeup, DomainError, Grading,
    InviteGeneration, MakeupPool, MakeupTerms, StudentGroup, StudentGroupId, Subject,
    TeachingCourse, TeachingCourseId, TelegramUserId, User, UserId,
};
use crate::pagination::{Page, PageRequest};
use crate::read_models::{
    AssignmentGrade, CourseRoster, CourseStudent, GradeSheet, RosterGroup, StudentAssignmentState,
    StudentAssignments, TeachingCourseDetails, UndecidedAssignment, VersionedAssignment,
};

#[derive(Clone, Debug)]
pub struct CourseInviteState {
    pub subject: Subject,
    pub groups: Vec<StudentGroup>,
    pub generation: InviteGeneration,
}

#[derive(Clone, Debug)]
pub struct StudentContact {
    pub student_id: UserId,
    pub telegram_user_id: TelegramUserId,
    pub display_name: String,
    pub group_code: String,
}

#[derive(Clone, Debug)]
pub struct StudentGrades {
    pub student_id: UserId,
    pub display_name: String,
    pub grades: Vec<AssignmentGrade>,
    pub grade_page: u32,
    pub next_grade_page: Option<u32>,
    work_total: u32,
    penalty_total: u32,
    max_total: u32,
}

impl StudentGrades {
    /// До проверки балл отсутствует, а не равен нулю. Такая сдача не участвует в сумме.
    pub fn work_total(&self) -> u32 {
        self.work_total
    }

    pub fn penalty_total(&self) -> u32 {
        self.penalty_total
    }

    pub fn total(&self) -> i64 {
        i64::from(self.work_total) - i64::from(self.penalty_total)
    }

    pub fn max_total(&self) -> u32 {
        self.max_total
    }
}

#[derive(Clone, Debug)]
pub struct StudentGradesCard {
    pub grades: StudentGrades,
    pub group_id: StudentGroupId,
    pub makeup_pool: Option<MakeupPool>,
}

#[derive(Clone, Debug)]
pub enum GradebookEntry {
    Groups(Vec<StudentGroup>),
    Students {
        group_id: StudentGroupId,
        students: Page<CourseStudent>,
    },
}

#[derive(Clone, Debug)]
pub struct CoursePage {
    pub course: TeachingCourseDetails,
    pub assignments: Page<Assignment>,
    pub course_makeup: Option<CourseMakeup>,
}

#[derive(Clone, Debug)]
pub struct CourseMakeupState {
    pub saved: Option<CourseMakeup>,
    pub undecided: Vec<UndecidedAssignment>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MakeupSettings {
    pub until: DateTime<Utc>,
    pub attempts: u16,
}

#[derive(Clone, Debug)]
pub struct MakeupDecision {
    pub grading: Grading,
    pub assignment_ids: Vec<AssignmentId>,
    pub terms: MakeupTerms,
}

#[derive(Clone, Debug)]
pub struct ConfigureMakeup {
    pub course_id: TeachingCourseId,
    pub actor: Actor,
    pub expected: Option<CourseMakeup>,
    pub settings: Option<MakeupSettings>,
    pub decisions: Vec<MakeupDecision>,
    pub now: DateTime<Utc>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct MakeupQuestion {
    pub enabled: bool,
    pub hint: Option<u16>,
}

#[derive(Clone, Debug)]
pub struct CourseService {
    pool: PgPool,
}

impl CourseService {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn list_for_teacher(
        &self,
        actor: Actor,
        page: PageRequest,
    ) -> AppResult<Page<TeachingCourseDetails>> {
        self.list_assigned(actor, false, page).await
    }

    pub async fn list_closed_for_teacher(
        &self,
        actor: Actor,
        page: PageRequest,
    ) -> AppResult<Page<TeachingCourseDetails>> {
        self.list_assigned(actor, true, page).await
    }

    async fn list_assigned(
        &self,
        actor: Actor,
        closed: bool,
        page: PageRequest,
    ) -> AppResult<Page<TeachingCourseDetails>> {
        let actor = load_actor(&self.pool, actor, "teacher").await?;

        if !actor.role().can_manage_assignments() {
            return Err(DomainError::PermissionDenied {
                action: "list teaching courses",
            }
            .into());
        }

        Ok(Page::from_rows(
            db::academic::list_teaching_courses_for_teacher(&self.pool, &actor, closed, page)
                .await?,
            page,
        ))
    }

    pub async fn find_for_teacher(
        &self,
        actor: Actor,
        course_id: TeachingCourseId,
    ) -> AppResult<TeachingCourseDetails> {
        load_managed_course_details(&self.pool, actor, course_id, "read teaching course").await
    }

    pub async fn course_invite(
        &self,
        actor: Actor,
        course_id: TeachingCourseId,
    ) -> AppResult<CourseInviteState> {
        let details =
            load_managed_course_details(&self.pool, actor, course_id, "read course invite").await?;
        details.course.ensure_open()?;
        let generation = db::course_invites::find_generation(&self.pool, course_id)
            .await?
            .required("course invite")?;

        Ok(CourseInviteState {
            subject: details.subject,
            groups: details.groups,
            generation,
        })
    }

    pub async fn rotate_course_invite(
        &self,
        actor: Actor,
        course_id: TeachingCourseId,
        expected: InviteGeneration,
    ) -> AppResult<CourseInviteState> {
        let details =
            load_managed_course_details(&self.pool, actor, course_id, "rotate course invite")
                .await?;
        details.course.ensure_open()?;
        let generation = super::on_conflict(
            db::course_invites::rotate(&self.pool, course_id, expected).await,
            AppError::CourseInviteChangedConcurrently,
        )?;

        Ok(CourseInviteState {
            subject: details.subject,
            groups: details.groups,
            generation,
        })
    }

    pub async fn gradebook(
        &self,
        actor: Actor,
        course_id: TeachingCourseId,
        group_id: StudentGroupId,
        page: PageRequest,
    ) -> AppResult<Page<StudentGrades>> {
        self.ensure_course_group(actor, course_id, group_id, "read course gradebook")
            .await?;

        let rows =
            db::submissions::course_gradebook_page(&self.pool, course_id, group_id, page).await?;
        Ok(Page::from_rows(
            group_grades(rows, PageRequest::default()),
            page,
        ))
    }

    pub async fn gradebook_entry(
        &self,
        actor: Actor,
        course_id: TeachingCourseId,
    ) -> AppResult<GradebookEntry> {
        let details =
            load_managed_course_details(&self.pool, actor, course_id, "read course students")
                .await?;
        let [group] = details.groups.as_slice() else {
            return Ok(GradebookEntry::Groups(details.groups));
        };
        let page = PageRequest::default();

        Ok(GradebookEntry::Students {
            group_id: group.id(),
            students: Page::from_rows(
                db::users::list_student_names(&self.pool, course_id, group.id(), page).await?,
                page,
            ),
        })
    }

    pub async fn gradebook_students(
        &self,
        actor: Actor,
        course_id: TeachingCourseId,
        group_id: StudentGroupId,
        page: PageRequest,
    ) -> AppResult<Page<CourseStudent>> {
        self.ensure_course_group(actor, course_id, group_id, "read course students")
            .await?;
        Ok(Page::from_rows(
            db::users::list_student_names(&self.pool, course_id, group_id, page).await?,
            page,
        ))
    }

    pub async fn roster(
        &self,
        actor: Actor,
        course_id: TeachingCourseId,
        page: PageRequest,
    ) -> AppResult<CourseRoster> {
        let details =
            load_managed_course_details(&self.pool, actor, course_id, "read course roster").await?;
        let rows = Page::from_rows(
            db::users::course_roster(&self.pool, course_id, page).await?,
            page,
        );

        Ok(CourseRoster {
            closed: details.course.is_closed(),
            subject: details.subject,
            groups: roster_groups(rows.items),
            page: rows.page,
            next_page: rows.next_page,
        })
    }

    pub async fn grade_sheet(
        &self,
        actor: Actor,
        course_id: TeachingCourseId,
    ) -> AppResult<Option<GradeSheet>> {
        let details =
            load_managed_course_details(&self.pool, actor, course_id, "read course grade sheet")
                .await?;
        let rows = db::grade_sheet::course_rows(&self.pool, course_id).await?;

        Ok(GradeSheet::assemble(details.subject, rows))
    }

    pub async fn student_grades(
        &self,
        actor: Actor,
        course_id: TeachingCourseId,
        student_id: UserId,
        page: PageRequest,
    ) -> AppResult<StudentGrades> {
        let (course, student, group_id) = self
            .managed_student(actor, course_id, student_id, "read student grades")
            .await?;

        load_student_grades(&self.pool, &course, group_id, student.id(), page).await
    }

    pub async fn student_grades_card(
        &self,
        actor: Actor,
        course_id: TeachingCourseId,
        student_id: UserId,
        page: PageRequest,
        now: DateTime<Utc>,
    ) -> AppResult<StudentGradesCard> {
        let (course, student, group_id) = self
            .managed_student(actor, course_id, student_id, "read student grades")
            .await?;
        let grades = load_student_grades(&self.pool, &course, group_id, student.id(), page).await?;
        let makeup_pool = active_makeup_pool(&self.pool, course_id, student.id(), now).await?;

        Ok(StudentGradesCard {
            grades,
            group_id,
            makeup_pool,
        })
    }

    pub async fn student_assignments(
        &self,
        actor: Actor,
        course_id: TeachingCourseId,
        student_id: UserId,
        page: PageRequest,
    ) -> AppResult<StudentAssignments> {
        let (course, student, group_id) = self
            .managed_student(actor, course_id, student_id, "read student assignments")
            .await?;
        let assignments =
            db::assignments::list_issued_to_group(&self.pool, course.id(), group_id, page).await?;
        let ids: Vec<_> = assignments.iter().map(Assignment::id).collect();
        let mut histories = db::submissions::load_histories(&self.pool, &ids, student.id()).await?;
        let rows = assignments
            .into_iter()
            .map(|assignment| StudentAssignmentState {
                history: histories.remove(&assignment.id()).unwrap_or_default(),
                assignment,
            })
            .collect();

        Ok(StudentAssignments {
            student,
            assignments: Page::from_rows(rows, page),
        })
    }

    pub async fn student_contact(
        &self,
        actor: Actor,
        course_id: TeachingCourseId,
        student_id: UserId,
    ) -> AppResult<StudentContact> {
        let (_, student, group_id) = self
            .managed_student(actor, course_id, student_id, "read student contact")
            .await?;
        let group = db::academic::find_student_group_by_id(&self.pool, group_id)
            .await?
            .required("student group")?;

        Ok(StudentContact {
            student_id: student.id(),
            telegram_user_id: student.telegram_user_id(),
            display_name: student.display_name().as_str().to_owned(),
            group_code: group.code().as_str().to_owned(),
        })
    }

    pub async fn course_page(
        &self,
        actor: Actor,
        course_id: TeachingCourseId,
        page: PageRequest,
        now: DateTime<Utc>,
    ) -> AppResult<CoursePage> {
        let course =
            load_managed_course_details(&self.pool, actor, course_id, "read teaching course")
                .await?;
        let assignments = Page::from_rows(
            db::assignments::list_for_course(&self.pool, course_id, page).await?,
            page,
        );

        Ok(CoursePage {
            course,
            assignments,
            course_makeup: self.find_active_makeup(course_id, now).await?,
        })
    }

    pub async fn makeup_state(
        &self,
        actor: Actor,
        course_id: TeachingCourseId,
    ) -> AppResult<CourseMakeupState> {
        load_managed_course(&self.pool, actor, course_id, "read course makeup").await?;

        Ok(CourseMakeupState {
            saved: db::makeup::find_course(&self.pool, course_id).await?,
            undecided: db::makeup::undecided_assignments(&self.pool, course_id).await?,
        })
    }

    pub async fn makeup_question(
        &self,
        actor: Actor,
        course_id: TeachingCourseId,
        grading: Grading,
        excluding: Option<AssignmentId>,
        now: DateTime<Utc>,
    ) -> AppResult<MakeupQuestion> {
        load_managed_course(&self.pool, actor, course_id, "read course makeup").await?;

        let enabled = self.find_active_makeup(course_id, now).await?.is_some();
        let hint = match grading {
            Grading::Score { max_score } if enabled => {
                db::makeup::common_credit(&self.pool, course_id, max_score, excluding).await?
            }
            Grading::Score { .. } | Grading::PassFail => None,
        };

        Ok(MakeupQuestion { enabled, hint })
    }

    pub async fn configure_makeup(
        &self,
        command: ConfigureMakeup,
    ) -> AppResult<Option<CourseMakeup>> {
        let mut tx = self.pool.begin().await?;

        let (actor, course) = load_managed_course_on(
            &mut tx,
            command.actor,
            command.course_id,
            "configure course makeup",
        )
        .await?;
        course.ensure_open()?;
        let settings = command
            .settings
            .map(|settings| {
                CourseMakeup::save(
                    command.expected,
                    settings.until,
                    settings.attempts,
                    command.now,
                )
            })
            .transpose()?;

        let saved = super::on_conflict(
            db::makeup::update_course(&mut *tx, course.id(), command.expected, settings).await,
            AppError::CourseMakeupChangedConcurrently,
        )?;
        if settings.is_some_and(|settings| settings.starts_new_pool(command.expected)) {
            db::makeup::clear_pool(&mut *tx, course.id()).await?;
        }
        for decision in &command.decisions {
            for &assignment_id in &decision.assignment_ids {
                decide_makeup(&mut tx, &course, &actor, assignment_id, decision).await?;
            }
        }

        tx.commit().await?;

        Ok(saved)
    }

    pub async fn student_makeup(
        &self,
        actor: Actor,
        course_id: TeachingCourseId,
        student_id: UserId,
        now: DateTime<Utc>,
    ) -> AppResult<Option<MakeupPool>> {
        let (_, student, _) = self
            .managed_student(actor, course_id, student_id, "read student makeup")
            .await?;

        active_makeup_pool(&self.pool, course_id, student.id(), now).await
    }

    pub async fn grant_makeup_attempt(
        &self,
        actor: Actor,
        course_id: TeachingCourseId,
        student_id: UserId,
        now: DateTime<Utc>,
    ) -> AppResult<MakeupPool> {
        let mut tx = self.pool.begin().await?;

        let (_, course) =
            load_managed_course_on(&mut tx, actor, course_id, "grant makeup attempt").await?;
        let (student, _) = load_course_student(&mut tx, &course, student_id).await?;
        let makeup = db::makeup::find_course(&mut *tx, course_id)
            .await?
            .ok_or(DomainError::MakeupNotOffered)?;

        let extra = db::makeup::lock_or_create_pool(&mut tx, course_id, student.id()).await?;
        db::makeup::set_extra_attempts(
            &mut tx,
            course_id,
            student.id(),
            makeup.grant_attempt(extra, now)?,
        )
        .await?;
        let pool = db::makeup::pool_for_student(&mut *tx, course_id, student.id())
            .await?
            .ok_or(DomainError::MakeupNotOffered)?;

        tx.commit().await?;

        Ok(pool)
    }

    async fn managed_student(
        &self,
        actor: Actor,
        course_id: TeachingCourseId,
        student_id: UserId,
        action: &'static str,
    ) -> AppResult<(TeachingCourse, User, StudentGroupId)> {
        let mut connection = self.pool.acquire().await?;
        let (_, course) = load_managed_course_on(&mut connection, actor, course_id, action).await?;
        let (student, group_id) = load_course_student(&mut connection, &course, student_id).await?;

        Ok((course, student, group_id))
    }

    async fn find_active_makeup(
        &self,
        course_id: TeachingCourseId,
        now: DateTime<Utc>,
    ) -> AppResult<Option<CourseMakeup>> {
        Ok(db::makeup::find_course(&self.pool, course_id)
            .await?
            .filter(|makeup| makeup.is_active_at(now)))
    }

    async fn ensure_course_group(
        &self,
        actor: Actor,
        course_id: TeachingCourseId,
        group_id: StudentGroupId,
        action: &'static str,
    ) -> AppResult<()> {
        let (_, course) = load_managed_course(&self.pool, actor, course_id, action).await?;
        if !course.includes_group(group_id) {
            return Err(AppError::NotFound {
                resource: "student group",
            });
        }

        Ok(())
    }
}

pub(super) async fn active_makeup_pool(
    executor: impl PgExecutor<'_>,
    course_id: TeachingCourseId,
    student_id: UserId,
    now: DateTime<Utc>,
) -> AppResult<Option<MakeupPool>> {
    Ok(
        db::makeup::pool_for_student(executor, course_id, student_id)
            .await?
            .filter(|pool| pool.course.is_active_at(now)),
    )
}

async fn load_student_grades(
    pool: &PgPool,
    course: &TeachingCourse,
    group_id: StudentGroupId,
    student_id: UserId,
    page: PageRequest,
) -> AppResult<StudentGrades> {
    let rows =
        db::submissions::one_student_grades(pool, course.id(), group_id, student_id, page).await?;
    group_grades(rows, page)
        .into_iter()
        .next()
        .required("student")
}

async fn decide_makeup(
    connection: &mut PgConnection,
    course: &TeachingCourse,
    actor: &User,
    assignment_id: AssignmentId,
    decision: &MakeupDecision,
) -> AppResult<()> {
    let Some(VersionedAssignment {
        mut assignment,
        revision,
    }) = db::assignments::find_versioned_by_id(&mut *connection, assignment_id).await?
    else {
        return Ok(());
    };
    if assignment.teaching_course_id() != course.id()
        || assignment.status() == AssignmentStatus::Archived
        || assignment.makeup().is_some()
        || assignment.grading() != decision.grading
    {
        return Ok(());
    }
    assignment.decide_makeup(course, actor, decision.terms)?;

    match db::assignments::update(&mut *connection, &assignment, revision).await {
        Err(db::DbError::Conflict { .. }) => Ok(()),
        result => Ok(result?),
    }
}

fn group_grades(
    rows: Vec<db::submissions::CourseGradeRow>,
    page: PageRequest,
) -> Vec<StudentGrades> {
    let mut students: Vec<StudentGrades> = Vec::new();
    for row in rows {
        match students.last_mut() {
            Some(last) if last.student_id == row.student_id => last.grades.extend(row.assignment),
            _ => students.push(StudentGrades {
                student_id: row.student_id,
                display_name: row.display_name,
                grades: row.assignment.into_iter().collect(),
                work_total: row.work_total,
                penalty_total: row.penalty_total,
                max_total: row.max_total,
                grade_page: page.page,
                next_grade_page: None,
            }),
        }
    }
    for student in &mut students {
        let grades = Page::from_rows(std::mem::take(&mut student.grades), page);
        student.grades = grades.items;
        student.next_grade_page = grades.next_page;
    }
    students
}

fn roster_groups(rows: Vec<db::users::CourseRosterRow>) -> Vec<RosterGroup> {
    let mut groups: Vec<RosterGroup> = Vec::new();
    for row in rows {
        match groups.last_mut() {
            Some(last) if last.code == row.group_code => last.students.extend(row.student),
            _ => groups.push(RosterGroup {
                code: row.group_code,
                size: row.group_size,
                issued: row.issued,
                students: row.student.into_iter().collect(),
            }),
        }
    }
    groups
}
