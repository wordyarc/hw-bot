use teloxide::payloads::{EditMessageTextSetters, SendMessageSetters};
use teloxide::types::MessageId;
use teloxide::{ApiError, RequestError};

use crate::app::{StudentAssignments, StudentWork, StudentWorkRow, TeacherAttempt};
use crate::bot::HandlerResult;
use crate::bot::callbacks::PageTarget;
use crate::bot::context::ActorChat;
use crate::bot::texts;
use crate::bot::timezone::BotTimezone;
use crate::bot::views::{
    list_text, paginated_keyboard, send_reply_chunks, send_screen,
    student_work_assignments_keyboard, student_work_keyboard,
};
use crate::domain::{AssignmentId, SubmissionId, TeachingCourseId, UserId};
use crate::pagination::PageRequest;
use crate::telegram::text::truncate;

const TITLE_LIMIT: usize = 100;
const REVIEWER_LIMIT: usize = 40;
const COMMENT_LIMIT: usize = 60;

pub(crate) async fn open(
    screen: ActorChat<'_>,
    assignment_id: AssignmentId,
    student_id: UserId,
) -> HandlerResult {
    let work = read(screen, assignment_id, student_id, 0).await?;
    screen
        .bot()
        .send_message(screen.chat_id(), card_text(&work, screen.timezone()))
        .reply_markup(student_work_keyboard(&work))
        .await?;
    Ok(())
}

pub(crate) async fn page(
    screen: ActorChat<'_>,
    message_id: MessageId,
    assignment_id: AssignmentId,
    student_id: UserId,
    page: u32,
) -> HandlerResult {
    let work = read(screen, assignment_id, student_id, page).await?;
    let text = card_text(&work, screen.timezone());
    let keyboard = student_work_keyboard(&work);
    match screen
        .bot()
        .edit_message_text(screen.chat_id(), message_id, &text)
        .reply_markup(keyboard.clone())
        .await
    {
        Ok(_) | Err(RequestError::Api(ApiError::MessageNotModified)) => Ok(()),
        Err(RequestError::Api(ApiError::MessageToEditNotFound | ApiError::MessageCantBeEdited)) => {
            screen
                .bot()
                .send_message(screen.chat_id(), text)
                .reply_markup(keyboard)
                .await?;
            Ok(())
        }
        Err(error) => Err(error.into()),
    }
}

pub(crate) async fn attempt(
    screen: ActorChat<'_>,
    source: MessageId,
    submission_id: SubmissionId,
) -> HandlerResult {
    let attempt = screen
        .services()
        .assignments
        .submission_for_teacher(screen.actor(), submission_id)
        .await?;
    send_reply_chunks(
        screen.bot(),
        screen.chat_id(),
        source,
        &attempt_text(&attempt, screen.timezone()),
    )
    .await
}

pub(crate) async fn show_student_assignments_page(
    screen: ActorChat<'_>,
    course_id: TeachingCourseId,
    student_id: UserId,
    page: PageRequest,
) -> HandlerResult {
    let StudentAssignments {
        student,
        assignments,
    } = screen
        .services()
        .courses
        .student_assignments(screen.actor(), course_id, student_id, page)
        .await?;
    let header = texts::student_assignments_header(student.display_name().as_str());
    let text = if assignments.items.is_empty() {
        format!("{header}\n\n{}", texts::STUDENT_ASSIGNMENTS_EMPTY)
    } else {
        list_text(
            &header,
            assignments.items.iter().map(|state| {
                let history = state.history;
                let mut marks = String::new();
                if history.has_pending_submission() {
                    marks.push_str(texts::STUDENT_PENDING_MARK);
                }
                if history.has_accepted_submission() {
                    marks.push_str(texts::STUDENT_ACCEPTED_MARK);
                }
                texts::student_assignment_entry(
                    state.assignment.status(),
                    state.assignment.title().as_str(),
                    history.submission_count(),
                    &marks,
                )
            }),
        )
    };
    let keyboard = paginated_keyboard(
        student_work_assignments_keyboard(course_id, student.id(), &assignments.items),
        PageTarget::StudentAssignments(course_id, student.id()),
        assignments.page,
        assignments.next_page,
    );
    send_screen(screen.bot(), screen.chat_id(), &text, keyboard).await?;
    Ok(())
}

async fn read(
    screen: ActorChat<'_>,
    assignment_id: AssignmentId,
    student_id: UserId,
    page: u32,
) -> HandlerResult<StudentWork> {
    Ok(screen
        .services()
        .assignments
        .student_work(
            screen.actor(),
            assignment_id,
            student_id,
            PageRequest::new(page),
            screen.now(),
        )
        .await?)
}

fn card_text(work: &StudentWork, timezone: &BotTimezone) -> String {
    let mut lines = vec![texts::student_work_header(
        &truncate(work.subject.name().as_str(), TITLE_LIMIT),
        &truncate(work.assignment.title().as_str(), TITLE_LIMIT),
        work.student.display_name().as_str(),
        &work.group_code,
        work.history.used_attempts(),
        work.history.allowed_attempts_for(&work.assignment),
    )];
    if let Some(pool) = work.makeup_pool {
        lines.push(texts::gradebook_makeup_attempts(
            pool.balance.remaining(),
            pool.balance.allowed(),
        ));
    }
    let rows = &work.submissions.items;
    if rows.is_empty() {
        lines.push(String::new());
        lines.push(
            match work.history.submission_count() {
                0 => texts::STUDENT_WORK_EMPTY,
                _ => texts::STUDENT_WORK_PAGE_EMPTY,
            }
            .to_owned(),
        );
    }
    for row in rows {
        lines.push(String::new());
        lines.extend(row_lines(row, timezone));
    }
    lines.join("\n")
}

fn row_lines(row: &StudentWorkRow, timezone: &BotTimezone) -> Vec<String> {
    if let Some(withdrawn_at) = row.withdrawn_at {
        let mut lines = vec![texts::withdrawn_row(
            row.attempt_number,
            &timezone.format_moment(withdrawn_at),
        )];
        lines.extend(texts::grade_line(row.kind, None));
        return lines;
    }
    let mut lines = vec![texts::student_work_row(
        row.attempt_number,
        texts::submission_status(row.status),
        &timezone.format_moment(row.submitted_at),
    )];
    lines.extend(texts::grade_line(row.kind, row.grade));
    let reviewer = row
        .reviewer_name
        .as_deref()
        .map(|name| truncate(name, REVIEWER_LIMIT));
    let comment = row.review_comment.as_deref().map(comment_start);
    lines.extend(texts::review_line(reviewer.as_deref(), comment.as_deref()));
    if row.counted {
        lines.push(texts::COUNTED_MARK.to_owned());
    }
    lines
}

fn comment_start(comment: &str) -> String {
    let mut lines = comment
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty());
    let first = lines.next().unwrap_or_default();
    match lines.next() {
        Some(_) => truncate(&format!("{first}..."), COMMENT_LIMIT),
        None => truncate(first, COMMENT_LIMIT),
    }
}

fn attempt_text(attempt: &TeacherAttempt, timezone: &BotTimezone) -> String {
    let submission = &attempt.submission;
    let grade = texts::grade_line(submission.kind(), submission.grade());
    let status = format!(
        "{} · {}",
        texts::submission_status(submission.status()),
        timezone.format_moment(submission.submitted_at())
    );
    format!(
        "{}\n\n{}",
        texts::teacher_attempt_header(
            attempt.subject.name().as_str(),
            attempt.assignment.title().as_str(),
            &attempt.student_name,
        ),
        texts::attempt(
            submission.attempt_number(),
            &status,
            grade.as_deref(),
            attempt.reviewer_name.as_deref(),
            submission.content().as_str(),
            submission.review_comment().map(|comment| comment.as_str()),
        )
    )
}

#[cfg(test)]
mod tests {
    use chrono::Duration;

    use super::*;
    use crate::domain::{
        ASSIGNMENT_TITLE_MAX_LEN, CourseMakeup, DISPLAY_NAME_MAX_LEN, DeductedFrom, Grade,
        LatePolicy, MAX_ATTEMPTS, MakeupPool, Review, ReviewDecision, STUDENT_GROUP_CODE_MAX_LEN,
        SUBJECT_NAME_MAX_LEN, Subject, SubjectId, SubmissionKind, SubmissionStatus,
        USER_TEXT_MAX_LEN,
    };
    use crate::pagination::Page;
    use crate::telegram::text::MESSAGE_LIMIT;
    use crate::test_support::{
        assignment, course_for, history, named_student, student_group, subject, submission, t0,
        teacher, vladivostok,
    };

    fn row(status: SubmissionStatus) -> StudentWorkRow {
        StudentWorkRow {
            submission_id: SubmissionId::new(),
            attempt_number: 2,
            kind: SubmissionKind::Regular,
            status,
            submitted_at: t0(),
            withdrawn_at: None,
            grade: None,
            reviewer_name: Some("Мария Петровна".to_owned()),
            review_comment: Some("Нет тестов".to_owned()),
            counted: false,
        }
    }

    fn text(row: &StudentWorkRow) -> String {
        row_lines(row, &vladivostok()).join("\n")
    }

    fn work(subject: Subject, title: &str, student: &str, group: &str) -> StudentWork {
        let teacher = teacher(1);
        let course = course_for(&student_group("group"), &teacher);
        let group = student_group(group);
        StudentWork {
            assignment: assignment(&course, &teacher).title(title).build(),
            subject,
            student: named_student(2, student, &group),
            group_code: group.code().as_str().to_owned(),
            history: history().used(3).build(),
            makeup_pool: None,
            pending: None,
            submissions: Page {
                items: Vec::new(),
                page: 0,
                next_page: None,
            },
        }
    }

    #[test]
    fn a_rejected_row_names_the_status_moment_reviewer_and_first_comment_line() {
        let rejected = StudentWorkRow {
            review_comment: Some("Нет тестов.\n\nДобавьте проверки.\n\nИ README.".to_owned()),
            ..row(SubmissionStatus::Rejected)
        };

        let text = text(&rejected);

        assert!(text.contains(texts::submission_status(SubmissionStatus::Rejected)));
        assert!(text.contains(&vladivostok().format_moment(t0())));
        assert!(text.contains("Мария Петровна"));
        assert!(text.contains("Нет тестов."));
        assert!(!text.contains("Добавьте проверки"));
    }

    #[test]
    fn a_late_grade_is_shown_by_the_line_of_the_student_history() {
        let late = LatePolicy::new(7, 2, 4, DeductedFrom::WorkScore)
            .unwrap()
            .late_penalty(1);
        let accepted = StudentWorkRow {
            grade: Some(Grade::new(8, 10, late)),
            ..row(SubmissionStatus::Accepted)
        };

        let text = text(&accepted);

        assert!(
            text.contains(&texts::grade_line(SubmissionKind::Regular, accepted.grade).unwrap())
        );
    }

    #[test]
    fn a_withdrawn_row_names_its_number_and_moment_without_grade_and_comment() {
        let withdrawn_at = t0() + Duration::hours(3);
        let withdrawn = StudentWorkRow {
            withdrawn_at: Some(withdrawn_at),
            reviewer_name: None,
            ..row(SubmissionStatus::Withdrawn)
        };

        assert_eq!(
            text(&withdrawn),
            texts::withdrawn_row(2, &vladivostok().format_moment(withdrawn_at))
        );
    }

    #[test]
    fn a_withdrawn_makeup_keeps_its_makeup_mark() {
        let withdrawn = StudentWorkRow {
            kind: SubmissionKind::Makeup,
            withdrawn_at: Some(t0() + Duration::hours(3)),
            reviewer_name: None,
            review_comment: None,
            ..row(SubmissionStatus::Withdrawn)
        };

        assert!(text(&withdrawn).contains(texts::MAKEUP_MARK));
    }

    #[test]
    fn the_counted_row_carries_the_grade_sheet_mark() {
        let counted = StudentWorkRow {
            kind: SubmissionKind::Makeup,
            counted: true,
            ..row(SubmissionStatus::Accepted)
        };

        assert!(text(&counted).contains(texts::COUNTED_MARK));
    }

    #[test]
    fn a_row_that_is_not_counted_has_no_grade_sheet_mark() {
        assert!(!text(&row(SubmissionStatus::Accepted)).contains(texts::COUNTED_MARK));
    }

    #[test]
    fn an_empty_history_and_an_empty_page_are_told_apart() {
        let mut empty = work(subject("Rust"), "Traits", "Student", "group");
        empty.history = history().build();
        let mut beyond = work(subject("Rust"), "Traits", "Student", "group");
        beyond.history = history().submissions(3).build();
        beyond.submissions.page = 4;

        assert!(card_text(&empty, &vladivostok()).contains(texts::STUDENT_WORK_EMPTY));
        assert!(card_text(&beyond, &vladivostok()).contains(texts::STUDENT_WORK_PAGE_EMPTY));
    }

    #[test]
    fn the_longest_values_fit_one_message() {
        let wide = |count: usize| "🦀".repeat(count);
        let mut work = work(
            Subject::new(SubjectId::new(), wide(SUBJECT_NAME_MAX_LEN)).unwrap(),
            &wide(ASSIGNMENT_TITLE_MAX_LEN),
            &wide(DISPLAY_NAME_MAX_LEN),
            &wide(STUDENT_GROUP_CODE_MAX_LEN),
        );
        let opened = CourseMakeup::open(t0() + Duration::days(30), 100, t0()).unwrap();
        work.makeup_pool = Some(MakeupPool {
            course: opened,
            balance: opened.balance(MAX_ATTEMPTS, 0),
        });
        let late = LatePolicy::new(7, 100, 1, DeductedFrom::WorkScore)
            .unwrap()
            .late_penalty(1);
        let comment = format!("{}\n{}", wide(USER_TEXT_MAX_LEN / 2), wide(10));
        work.submissions.items = (0..10)
            .map(|_| StudentWorkRow {
                attempt_number: MAX_ATTEMPTS,
                grade: Some(Grade::new(1, 100, late)),
                reviewer_name: Some(wide(DISPLAY_NAME_MAX_LEN)),
                review_comment: Some(comment.clone()),
                counted: true,
                ..row(SubmissionStatus::Accepted)
            })
            .collect();

        let card = card_text(&work, &vladivostok());

        assert!(
            card.encode_utf16().count() <= MESSAGE_LIMIT,
            "{} units",
            card.encode_utf16().count()
        );
    }

    #[test]
    fn the_full_text_of_a_reviewed_attempt_names_the_reviewer() {
        let teacher = teacher(1);
        let group = student_group("group");
        let course = course_for(&group, &teacher);
        let student = named_student(2, "Student", &group);
        let work = assignment(&course, &teacher).published().build();
        let mut sent = submission(&work, &student).build();
        sent.review(
            &work,
            &course,
            &teacher,
            Review {
                decision: ReviewDecision::Reject,
                score: None,
                comment: "Нет тестов".to_owned(),
                reviewed_at: sent.submitted_at() + Duration::hours(1),
            },
        )
        .unwrap();
        let reviewer = teacher.display_name().as_str();
        let attempt = TeacherAttempt {
            subject: subject("Backend"),
            assignment: work,
            student_name: "Student".to_owned(),
            submission: sent,
            reviewer_name: Some(reviewer.to_owned()),
        };

        let text = attempt_text(&attempt, &vladivostok());

        assert!(text.contains(&texts::reviewer_line(reviewer)), "{text}");
    }
}
