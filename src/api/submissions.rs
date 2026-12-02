use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::ApiPath as Path;
use crate::api::{Actor, ApiError, AppState, JsonBody};
use crate::app::{SubmissionWithReviewer, SubmitHomework, WithdrawSubmission};
use crate::domain::{
    AssignmentId, DeductedFrom, Grade, Submission, SubmissionId, SubmissionKind, SubmissionStatus,
    UserId,
};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubmitHomeworkRequest {
    content: String,
}

#[derive(Debug, Serialize)]
pub struct SubmissionResponse {
    id: Uuid,
    assignment_id: Uuid,
    student_id: Uuid,
    kind: SubmissionKind,
    attempt_number: u16,
    content: String,
    status: SubmissionStatus,
    submitted_at: DateTime<Utc>,
    reviewed_by: Option<Uuid>,
    reviewed_at: Option<DateTime<Utc>>,
    review_comment: Option<String>,
    withdrawn_at: Option<DateTime<Utc>>,
    raw_score: Option<u16>,
    max_score: Option<u16>,
    late_periods: Option<u32>,
    penalty: Option<u16>,
    penalty_deducted_from: Option<DeductedFrom>,
    work_score: Option<u16>,
    course_total_penalty: Option<u16>,
}

impl From<&Submission> for SubmissionResponse {
    fn from(submission: &Submission) -> Self {
        Self {
            id: submission.id().as_uuid(),
            assignment_id: submission.assignment_id().as_uuid(),
            student_id: submission.student_id().as_uuid(),
            kind: submission.kind(),
            attempt_number: submission.attempt_number(),
            content: submission.content().as_str().to_owned(),
            status: submission.status(),
            submitted_at: submission.submitted_at(),
            reviewed_by: submission.reviewed_by().map(UserId::as_uuid),
            reviewed_at: submission.reviewed_at(),
            review_comment: submission
                .review_comment()
                .map(|comment| comment.as_str().to_owned()),
            withdrawn_at: submission.withdrawn_at(),
            raw_score: submission.grade().map(Grade::raw_score),
            max_score: submission.grade().map(Grade::max_score),
            late_periods: submission.grade().map(Grade::late_periods),
            penalty: submission.grade().map(Grade::penalty),
            penalty_deducted_from: submission.grade().and_then(Grade::deducted_from),
            work_score: submission.grade().map(Grade::work_score),
            course_total_penalty: submission.grade().map(Grade::course_total_penalty),
        }
    }
}

impl From<&SubmissionWithReviewer> for SubmissionResponse {
    fn from(item: &SubmissionWithReviewer) -> Self {
        (&item.submission).into()
    }
}

pub async fn submit_homework(
    State(state): State<AppState>,
    actor: Actor,
    Path(assignment_id): Path<AssignmentId>,
    JsonBody(request): JsonBody<SubmitHomeworkRequest>,
) -> Result<(StatusCode, Json<SubmissionResponse>), ApiError> {
    let command = SubmitHomework {
        assignment_id,
        actor,
        content: request.content,
        submitted_at: Utc::now(),
        allow_makeup: true,
    };

    let submitted = state
        .application
        .submissions
        .submit_homework(command)
        .await?;

    Ok((
        StatusCode::CREATED,
        Json(SubmissionResponse::from(&submitted.submission)),
    ))
}

pub async fn withdraw_submission(
    State(state): State<AppState>,
    actor: Actor,
    Path(submission_id): Path<SubmissionId>,
) -> Result<Json<SubmissionResponse>, ApiError> {
    let command = WithdrawSubmission {
        submission_id,
        actor,
        withdrawn_at: Utc::now(),
    };

    let withdrawn = state.application.submissions.withdraw(command).await?;

    Ok(Json(SubmissionResponse::from(&withdrawn)))
}
