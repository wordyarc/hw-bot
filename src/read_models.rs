use chrono::{DateTime, Utc};

use crate::domain::{
    Assignment, AssignmentId, Grade, Grading, MakeupPool, StoredFileMetadata, StudentGroup,
    Subject, SubjectId, Submission, SubmissionHistory, SubmissionId, SubmissionKind,
    SubmissionStatus, TeachingCourse, TeachingCourseId, User, UserId,
};
use crate::pagination::Page;

mod grade_sheet;

pub use grade_sheet::{
    AcceptedWork, GradeSheet, GradeSheetCell, GradeSheetColumn, GradeSheetGroup, GradeSheetRow,
    GradeSheetStudent, LateMark, ScoreCell, SubmissionStates,
};

#[derive(Clone, Debug)]
pub struct TeachingCourseDetails {
    pub course: TeachingCourse,
    pub subject: Subject,
    pub groups: Vec<StudentGroup>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OfferedCourse {
    pub course_id: TeachingCourseId,
    pub subject: Subject,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StudentListItem {
    pub student_id: UserId,
    pub display_name: String,
    pub group_code: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StudentEnrollment {
    pub course_id: TeachingCourseId,
    pub subject_name: String,
    pub blocking_submissions: u32,
}

#[derive(Clone, Debug)]
pub struct CourseStudent {
    pub student_id: UserId,
    pub display_name: String,
}

#[derive(Clone, Debug)]
pub struct CourseRoster {
    pub subject: Subject,
    pub closed: bool,
    pub groups: Vec<RosterGroup>,
    pub page: u32,
    pub next_page: Option<u32>,
}

#[derive(Clone, Debug)]
pub struct RosterGroup {
    pub code: String,
    pub size: u32,
    pub issued: u32,
    pub students: Vec<RosterStudent>,
}

#[derive(Clone, Debug)]
pub struct RosterStudent {
    pub position: u32,
    pub display_name: String,
    pub accepted: u32,
}

#[derive(Clone, Debug)]
pub struct AssignmentGrade {
    pub assignment_id: AssignmentId,
    pub title: String,
    pub max_score: u16,
    pub score: Option<GradebookScore>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GradebookScore {
    pub work_score: u16,
    pub course_total_penalty: u16,
    pub makeup: bool,
}

#[derive(Clone, Debug)]
pub struct QueuePlace {
    pub assignment_id: AssignmentId,
    pub subject_name: String,
    pub assignment_title: String,
    pub submitted_at: DateTime<Utc>,
    pub position: u32,
    pub total: u32,
}

#[derive(Clone, Debug)]
pub struct PendingSubmission {
    pub submission_id: SubmissionId,
    pub kind: SubmissionKind,
    pub subject_name: String,
    pub assignment_title: String,
    pub student_name: String,
    pub submitted_at: DateTime<Utc>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SubjectQueue {
    pub subject_id: SubjectId,
    pub subject_name: String,
    pub pending: u32,
}

#[derive(Clone, Debug)]
pub struct AssignmentStudentSummary {
    pub student: User,
    pub group_code: String,
    pub history: SubmissionHistory,
}

#[derive(Clone, Debug)]
pub struct VersionedAssignment {
    pub assignment: Assignment,
    pub revision: i64,
}

#[derive(Clone, Debug)]
pub struct StoredSubject {
    pub subject: Subject,
    pub sandbox: bool,
}

#[derive(Clone, Debug)]
pub struct StoredFile {
    pub metadata: StoredFileMetadata,
    pub telegram_file_id: Option<String>,
}

#[derive(Clone, Copy, Debug)]
pub struct UserStatistics {
    pub assignments: u32,
    pub pending: u32,
    pub courses: u32,
}

#[derive(Clone, Debug)]
pub struct UndecidedAssignment {
    pub assignment_id: AssignmentId,
    pub title: String,
    pub grading: Grading,
}

#[derive(Clone, Debug)]
pub struct StudentWork {
    pub assignment: Assignment,
    pub subject: Subject,
    pub student: User,
    pub group_code: String,
    pub history: SubmissionHistory,
    pub makeup_pool: Option<MakeupPool>,
    pub pending: Option<SubmissionId>,
    pub submissions: Page<StudentWorkRow>,
}

#[derive(Clone, Debug)]
pub struct StudentWorkRow {
    pub submission_id: SubmissionId,
    pub attempt_number: u16,
    pub kind: SubmissionKind,
    pub status: SubmissionStatus,
    pub submitted_at: DateTime<Utc>,
    pub withdrawn_at: Option<DateTime<Utc>>,
    pub grade: Option<Grade>,
    pub reviewer_name: Option<String>,
    pub review_comment: Option<String>,
    pub counted: bool,
}

#[derive(Clone, Debug)]
pub struct SubmissionWithReviewer {
    pub submission: Submission,
    pub reviewer_name: Option<String>,
}

#[derive(Clone, Debug)]
pub struct TeacherAttempt {
    pub subject: Subject,
    pub assignment: Assignment,
    pub student_name: String,
    pub submission: Submission,
    pub reviewer_name: Option<String>,
}

#[derive(Clone, Debug)]
pub struct StudentAssignments {
    pub student: User,
    pub assignments: Page<StudentAssignmentState>,
}

#[derive(Clone, Debug)]
pub struct StudentAssignmentState {
    pub assignment: Assignment,
    pub history: SubmissionHistory,
}
