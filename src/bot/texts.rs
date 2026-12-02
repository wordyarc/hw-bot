use chrono::{DateTime, TimeDelta, Utc};

use crate::domain::{
    AssignmentStatus, DeductedFrom, Grade, Grading, LatePenalty, MAX_LATE_PERIOD_DAYS,
    MAX_LATE_PERIODS, MAX_LATENESS_DAYS, MAX_MAKEUP_ATTEMPTS, MAX_PENALTY_PER_PERIOD, MakeupTerms,
    ReviewDecision, Role, SubmissionKind, SubmissionStatus,
};

mod admin;
mod grade_sheet;

pub use admin::*;
pub use grade_sheet::*;

pub const BUTTON_ASSIGNMENTS: &str = "📚 Мои задания";
pub const BUTTON_ARCHIVE: &str = "🗄 Архив";
pub const BUTTON_QUEUE: &str = "⏳ Очередь проверки";
pub const BUTTON_REVIEW: &str = "✅ Проверить работы";
pub const BUTTON_COURSES: &str = "📘 Мои предметы";
pub const BUTTON_SANDBOX: &str = "🧪 Песочница";
pub const BUTTON_PROFILE: &str = "👤 Профиль";
pub const BUTTON_HELP: &str = "❓ Помощь";
pub const MENU_PLACEHOLDER: &str = "Выберите пункт меню";

pub const BUTTON_STUDENT_CONTACT: &str = "👤 Контакт студента";
pub const BUTTON_OPEN_TELEGRAM: &str = "↗ Открыть в Telegram";
pub const BUTTON_REFRESH_CONTACT: &str = "🔄 Обновить контакт";
pub const BUTTON_RETRY_CONTACT: &str = "Повторить";
pub const CONTACT_NO_USERNAME: &str = "Публичный username не указан.";
pub const CONTACT_RESTRICTED: &str =
    "У студента нет публичного username, а ссылка на аккаунт ограничена настройками приватности.";
pub const CONTACT_UNAVAILABLE: &str = "Контакт сейчас недоступен.";
pub const CONTACT_LOOKUP_FAILED: &str = "Не удалось получить контакт. Попробуйте ещё раз.";
pub const CONTACT_PERSONAL_ACCOUNT: &str =
    "Откройте Telegram, чтобы написать со своего личного аккаунта.";

pub fn student_contact_header(name: &str, group: &str) -> String {
    format!("👤 {name}\nГруппа: {group}")
}

pub fn contact_username(username: &str) -> String {
    format!("Telegram: @{username}")
}

pub const GUEST_NEEDS_INVITE: &str = "Чтобы открыть задания, сначала зарегистрируйтесь. Сейчас у вас нет регистрации.\n\n\
    Вы студент? Попросите у преподавателя ссылку-приглашение предмета и перейдите по ней. По ссылке бот спросит вашу группу.\n\
    Если вы преподаватель, попросите администратора добавить вас в бот.";
pub const GUEST_START_DESCRIPTION: &str = "Как получить доступ";
pub const GUEST_HELP_DESCRIPTION: &str = "Помощь с подключением";
pub const USE_THE_MENU: &str =
    "Меню находится под полем ввода. Выберите пункт или вызовите меню командой /menu.";
pub const SUBMISSION_PROMPT: &str =
    "Пришлите ссылку на работу или её текст. Всё должно быть в одном сообщении.";
pub const STUDENT_QUEUE_EMPTY: &str = "⏳ Сейчас у вас нет работ на проверке.";
pub const QUEUE_NO_TEACHER: &str =
    "У этого предмета пока нет преподавателя. Попросите администратора бота назначить его.";
pub const QUEUE_FIRST: &str = "Ваша работа первая в очереди.";
pub const REVIEW_QUEUE_EMPTY: &str = "🎉 Работ на проверку пока нет.";
pub const REVIEW_COMMENT_PROMPT: &str = "Объясните студенту своё решение. Комментарий обязателен и для принятой, и для отклонённой работы:";
pub const REVIEW_DECISION_RESET: &str = "Решение не сохранено. Выберите его заново кнопками ниже.";
pub const REVIEW_GRADING_CHANGED: &str = "Решение не удалось сохранить: у задания теперь другая шкала оценивания. Ниже обновлённая карточка. Проверьте работу по ней ещё раз.";
pub const FILE_DOWNLOAD_FAILED: &str = "Файл не скачался. Повторите отправку.";
pub const FILE_SEND_FAILED: &str = "Файл не отправился. Нажмите кнопку файла ещё раз.";
pub const ASSIGNMENT_FILES_SEND_FAILED: &str = "Не удалось отправить все вложения. Откройте задание ещё раз, чтобы повторить. Действия с заданием доступны выше.";
pub const BUTTON_REOPEN_ASSIGNMENT: &str = "🔄 Открыть задание снова";
pub const STALE_BUTTON: &str = "Действие не выполнено: эта кнопка больше не действует. Через /menu откройте нужный экран заново.";

pub const FILE_DELETE_CONFIRM: &str = "Задание уже выдано студентам. Удалить из него это вложение?";
pub const LATE_POLICY_QUESTION: &str = "Разрешить сдавать работы с опозданием?";
pub const DEDUCTED_FROM_HINT: &str = "За опоздание назначается штраф. Его можно учитывать двумя способами:\n\
    • в балле работы: опоздавший теряет баллы за эту работу, и для того же балла её нужно сделать лучше;\n\
    • в итоге по предмету: балл работы отражает только качество, а штрафы копятся отдельно и вычитаются из суммы баллов по предмету.";
pub const SUBMISSIONS_CLOSE_LABEL: &str = "Приём работ:";
pub const LATE_PENALTY_LABEL: &str = "Штраф, если сдать сейчас:";

pub fn current_late_penalty(points: u16) -> String {
    format!("{LATE_PENALTY_LABEL} −{points}")
}

pub const DEADLINE_QUESTION: &str =
    "До какого числа принимать работы? После этого срока сдать уже нельзя.";
pub const NO_PENALTY_QUESTION: &str = "До какого числа можно сдать без штрафа?";
pub const DEADLINE_IN_FUTURE: &str = "Нужен срок в будущем. Указанные дата или время уже прошли.";
pub const DEADLINE_PASSED: &str = "срок прошёл";
pub const GRADING_QUESTION: &str = "Как будете оценивать работу?";
pub const ATTEMPTS_QUESTION: &str = "Сколько попыток будет у каждого студента?";
pub const ASSIGNMENT_TITLE_PROMPT: &str = "Напишите короткое название задания:";
pub const ASSIGNMENT_BODY_PROMPT: &str = "Пришлите текст задания одним сообщением:";
pub const TERMS_CONFIRM: &str = "Проверьте условия и сохраните, если всё верно:";
pub const SCHEDULE_HEADER: &str = "📅 Баллы с учётом опоздания:";
pub const SCHEDULE_TOTAL_HEADER: &str = "📅 Штраф в итог по предмету с учётом опоздания:";
pub const TERMS_SAVED: &str = "Новые условия сохранены.";
pub const DRAFT_CREATED: &str =
    "📝 Задание сохранено как черновик. Проверьте условия, прежде чем публиковать:";
pub const CHOOSE_BUTTON: &str = "Выберите ответ кнопкой выше или отправьте /cancel для отмены.";
pub const CHOOSE_REVIEW_DECISION: &str = "Нажмите «Принять» или «Отклонить» под работой.";
pub const CHOOSE_ASSIGNMENT_ACTION: &str = "Нажмите нужную кнопку под заданием.";
pub const CHOOSE_ACTION_ABOVE: &str = "Нажмите нужную кнопку выше.";
pub const CHOOSE_FILE_ACTION: &str = "Нажмите нужную кнопку под списком вложений.";
pub const CONFIRM_FILE_DELETION: &str = "Удаление нужно подтвердить кнопкой выше.";
pub const CHOOSE_STUDENT: &str = "Нажмите на имя студента в списке выше.";
pub const STRICT_AFTER_DEADLINE: &str = "Позже сдать работу нельзя.";
pub const BUTTON_STRICT: &str = "Нет, закрыть приём";
pub const BUTTON_LATE_WORK_SCORE: &str = "Да, штраф снижает балл работы";
pub const BUTTON_LATE_COURSE_TOTAL: &str = "Да, штраф вычитается из итога";
pub const BUTTON_EDIT_DATES: &str = "⏰ Сроки и штраф";
pub const BUTTON_SAVE_TERMS: &str = "Сохранить условия";
pub const BUTTON_CANCEL_TERMS: &str = "Отменить изменения";
pub const SUBMIT_UNTIL: &str = "Срок:";
pub const NO_PENALTY_UNTIL: &str = "Срок без штрафа:";
pub const PENALTY_LABEL: &str = "Штраф:";
pub const DEDUCTED_FROM_LABEL: &str = "Учёт штрафа:";
pub const PERIOD_LABEL: &str = "Период:";
pub const LATENESS_LABEL: &str = "Опоздание:";
pub const CLOSED_ON: &str = "Приём работ закрыт";
pub const ARCHIVED_CLOSED: &str = "📦 Задание в архиве, приём работ закрыт.";
pub const WHOLE_DAY_HINT: &str =
    "Можно написать дату сообщением. Без указания времени она означает приём до конца этого дня.";
pub const MAX_SCORE_LABEL: &str = "🏅 Максимум:";
pub const PASS_FAIL_LABEL: &str = "🏅 Оценивание: зачёт/незачёт";
pub const BUTTON_SAVE_DRAFT: &str = "💾 Сохранить черновик";
pub const BUTTON_CANCEL_CREATION: &str = "✖️ Отменить создание";
pub const BUTTON_BACK: &str = "⬅️ Назад";
pub const BUTTON_DATE_OPTIONS: &str = "⬅️ К способам выбора";
pub const BUTTON_STAY: &str = "Продолжить настройку";
pub const BUTTON_EXIT: &str = "Выйти без сохранения";
pub const TERMS_EXIT_QUESTION: &str =
    "Всё введённое в этой форме будет потеряно. Выйти без сохранения?";
pub const DRAFT_DISCARDED: &str =
    "Вы отменили создание. Задание не создано, введённые данные не сохранены.";
pub const TERMS_DISCARDED: &str = "У задания остались прежние условия: изменения отменены.";
pub const TERMS_CONFLICT: &str = "Сохранение отменено: другой преподаватель успел изменить задание. Ваша правка не записана. Сверьтесь с текущими условиями ниже.";
pub const DATE_FORMAT: &str = "Пришлите дату в формате ДД.ММ.ГГГГ или ДД.ММ.ГГГГ ЧЧ:ММ.";
pub const TIMEZONE_LABEL: &str = "🕒 Часовой пояс:";
pub const INTEGER_REQUIRED: &str = "Напишите целое число, без дробной части.";
pub const INVALID_TERMS: &str =
    "Продолжить не удалось. Проверьте, согласованы ли срок и условия опоздания.";
pub const HORIZON_OUT_OF_RANGE: &str = "С такими условиями дата окончания приёма выходит за допустимые пределы. Попробуйте другой срок или разрешите меньше дней опоздания.";
pub const DEADLINE_AFTER_CREATION: &str = "Срок сдачи должен быть позже даты создания задания.";
pub const INVALID_DURATION_DATE: &str =
    "Выберите дату после срока сдачи, в пределах разрешённого опоздания.";
pub const DURATION_QUESTION: &str = "Как долго принимать работы после срока?";
pub const DURATION_DATE_QUESTION: &str = "Укажите, до какой даты разрешить сдачу с опозданием. Этот промежуток бот округлит вверх до целого числа периодов. Рассчитанную дату он покажет для подтверждения.";
pub const PAST_PENALTY_WARNING: &str =
    "⚠️ Штраф начнёт действовать сразу: выбранный срок уже в прошлом.";
pub const PAST_STRICT_WARNING: &str =
    "⚠️ Сохранение сразу закроет приём работ, потому что выбранный срок уже прошёл.";
pub const NAME_REQUIRED: &str = "Вы не указали имя. Как вас зовут?";
pub const TITLE_REQUIRED: &str = "У задания нет названия. Как его назвать?";
pub const BODY_REQUIRED: &str = "Опишите, что нужно сделать студентам: текст задания пока пуст.";
pub const TEXT_REQUIRED: &str = "Отправьте ответ текстовым сообщением.";
pub const REGISTRATION_COMPLETE: &str = "🎉 Вы зарегистрированы! Теперь можно открыть задания.";
pub const FILE_SIZE_MISMATCH: &str = "Telegram сообщил другой размер файла, чем получилось скачать. Попробуйте отправить файл снова.";
pub const INVITE_REUSE_HINT: &str = "Перешлите эту ссылку всему потоку, например в общий чат. По ней зарегистрируется студент любой группы предмета: бот спросит, в какой группе он учится.";
pub const INVITE_ROTATION_CONFIRM: &str = "После перевыпуска старая ссылка этого предмета сразу перестанет работать. На доступ уже зарегистрированных студентов это не повлияет. Создать новую ссылку?";
pub const REVIEW_SAVED: &str =
    "✅ Проверка сохранена. Студент получит от бота результат вместе с вашим комментарием.";

pub fn period_question() -> String {
    format!(
        "Выберите длину периода опоздания или отправьте число дней от 1 до {MAX_LATE_PERIOD_DAYS}."
    )
}

pub fn period_prompt() -> String {
    format!("Укажите длину периода опоздания в днях: целое число от 1 до {MAX_LATE_PERIOD_DAYS}.")
}

pub fn timezone_note(timezone: &str) -> String {
    format!(
        "{TIMEZONE_LABEL} {timezone}. Указывайте время в этом поясе. В нём же показаны все сроки."
    )
}

pub fn registration_group_prompt(subject: &str) -> String {
    format!(
        "Регистрация по ссылке предмета «{subject}».\n\nВыберите свою группу. После регистрации сменить её нельзя."
    )
}

pub fn registration_subjects_prompt(group: &str) -> String {
    format!(
        "Группа для регистрации: {group}.\n\nОтметьте предметы, на которые вы ходите, и нажмите «Продолжить». Отписаться от предмета самому потом нельзя."
    )
}

pub fn registration_prompt(group: &str, subjects: &[&str]) -> String {
    let subjects = match subjects {
        [] => String::new(),
        subjects => format!("\n{}", chosen_subjects(subjects)),
    };
    format!("Группа для регистрации: {group}.{subjects}\n\nНапишите, как вас зовут.")
}

pub fn chosen_subjects(subjects: &[&str]) -> String {
    match subjects {
        [] => "Предметы: не выбраны.".to_owned(),
        subjects => format!("Предметы: {}.", subjects.join(", ")),
    }
}

pub const SUBJECTS_REQUIRED: &str = "Отметьте хотя бы один предмет.";
pub const SUBJECTS_CHANGED: &str = "Список доступных предметов изменился.";
pub const ENROLLMENT_PROMPT: &str = "Вашей группе доступны ещё предметы. Отметьте те, на которые вы ходите, и нажмите «Продолжить». Отписаться от предмета самому потом нельзя.";

pub fn enrollment_complete(subjects: &[&str]) -> String {
    format!("✅ Вы записаны. {}", chosen_subjects(subjects))
}

pub fn groups_line(codes: &[&str]) -> String {
    let label = if codes.len() == 1 {
        "Группа"
    } else {
        "Группы"
    };
    format!("👥 {label}: {}", codes.join(", "))
}

pub fn home_greeting(name: &str) -> String {
    format!("👋 Здравствуйте, {name}!\nВыберите действие в меню под полем ввода.")
}

pub fn text_too_long(field: &str, max_len: usize) -> String {
    format!("{field}: текст длиннее {max_len} символов. Пришлите сокращённый вариант.")
}

pub fn text_with_links_too_long(field: &str, max_len: usize) -> String {
    format!(
        "{field}: вместе с адресами скрытых ссылок текст длиннее {max_len} символов. \
        Бот записывает адрес каждой ссылки рядом с её текстом. Сократите текст или ссылки."
    )
}

pub fn review_score_question(max_score: u16, late: Option<LatePenalty>) -> String {
    let question = format!("Сначала поставьте балл от 0 до {max_score}.");
    match late {
        None => question,
        Some(late) if late.deducted_from() == DeductedFrom::WorkScore => format!(
            "{question} Ставьте балл без учёта штрафа: бот сам вычтет штраф −{} из балла работы.",
            late.points()
        ),
        Some(late) => format!(
            "{question} Штраф −{} балл работы не снижает: бот вычтет его из итога по предмету.",
            late.points()
        ),
    }
}

pub fn horizon_too_long(max_days: u32) -> String {
    format!(
        "Сократите длину периода или число периодов: разрешить опоздание можно максимум на {max_days} дней."
    )
}

pub fn lateness_duration(days: u16, periods: u16) -> String {
    if days == 7 {
        format!("{periods} нед.")
    } else {
        format!(
            "{periods} {} по {days} дн.",
            plural(u32::from(periods), "период", "периода", "периодов")
        )
    }
}

fn plural(value: u32, one: &'static str, few: &'static str, many: &'static str) -> &'static str {
    match (value % 100, value % 10) {
        (11..=14, _) => many,
        (_, 1) => one,
        (_, 2..=4) => few,
        _ => many,
    }
}

pub fn periods_question(days: u16) -> String {
    format!(
        "{DURATION_QUESTION} В одном периоде {days} дн. Сколько периодов разрешить? Введите число от 1 до {MAX_LATE_PERIODS}. Вместе они должны укладываться в {MAX_LATENESS_DAYS} дней."
    )
}

pub fn schedule_free_row(until: &str, max_score: u16) -> String {
    format!("• до {until} — без штрафа, {max_score} из {max_score}")
}

pub fn schedule_penalty_row(until: &str, penalty: u16, score: u16, max_score: u16) -> String {
    format!("• до {until} — штраф −{penalty}, {score} из {max_score}")
}

pub fn schedule_free_total_row(until: &str) -> String {
    format!("• до {until} — без штрафа")
}

pub fn schedule_total_row(until: &str, penalty: u16) -> String {
    format!("• до {until} — штраф −{penalty} в итог")
}

pub fn schedule_skipped(periods: u32) -> String {
    format!(
        "• … ещё {periods} {}",
        plural(periods, "период", "периода", "периодов")
    )
}

pub fn schedule_closed(since: &str) -> String {
    format!("• с {since} — приём закрыт")
}

pub fn closing_change(before: &str, after: &str) -> String {
    format!("{SUBMISSIONS_CLOSE_LABEL} было {before} → стало {after}.")
}

pub fn queue_ahead(position: u32) -> String {
    match position {
        0 => QUEUE_NO_TEACHER.to_owned(),
        1 => QUEUE_FIRST.to_owned(),
        _ => format!("Перед вашей работой в очереди: {}", position - 1),
    }
}

pub fn number_prompt(max: u16) -> String {
    format!("Введите целое число от 1 до {max}.")
}

fn each_started_period(period_days: u16) -> String {
    if period_days == 7 {
        "каждую начавшуюся неделю".to_owned()
    } else {
        format!("каждый начавшийся период в {period_days} дн.")
    }
}

pub fn penalty_question(period_days: u16) -> String {
    format!(
        "Какой штраф в баллах назначить за {} опоздания?",
        each_started_period(period_days)
    )
}

pub fn penalty_rule(period_days: u16, penalty_per_period: u16) -> String {
    format!(
        "{PENALTY_LABEL} −{} за {} опоздания после срока.",
        points(penalty_per_period),
        each_started_period(period_days)
    )
}

pub fn deducted_from_line(deducted_from: DeductedFrom) -> String {
    let description = match deducted_from {
        DeductedFrom::WorkScore => "снижает балл работы.",
        DeductedFrom::CourseTotal => "вычитается из итога по предмету, балл работы не снижает.",
    };
    format!("{DEDUCTED_FROM_LABEL} {description}")
}

pub fn points(value: u16) -> String {
    format!(
        "{value} {}",
        plural(u32::from(value), "балл", "балла", "баллов")
    )
}

const CANCEL_HINT: &str = "/cancel — отменить";

pub fn input_prompt(prompt: &str) -> String {
    format!("{prompt}\n\n{CANCEL_HINT}")
}

pub fn submission_queued() -> String {
    format!(
        "✅ Ваша работа в очереди на проверку. После проверки бот сообщит результат отдельным сообщением. Сколько работ перед вашей, можно посмотреть в «{BUTTON_QUEUE}»."
    )
}

pub fn student_help() -> String {
    format!(
        "❓ Как сдавать работы\n\n\
        Начните с раздела «{BUTTON_ASSIGNMENTS}». Откройте нужное задание и посмотрите сроки, условия и оставшиеся попытки. Кнопка «{BUTTON_SUBMIT}» открывает сдачу: отправьте ссылку или текст работы одним сообщением.\n\n\
        Пока работа ждёт проверки, в «{BUTTON_QUEUE}» можно посмотреть, сколько работ стоят перед ней. Определить время проверки по этому числу нельзя.\n\n\
        Решение преподавателя и его комментарий придут от бота после проверки. Если работу отклонили, повторная сдача доступна до закрытия приёма, пока есть попытки. Условия штрафа за опоздание смотрите в задании.\n\n\
        Заметили ошибку в оформлении уже после отправки? Нажмите «{BUTTON_WITHDRAW}» под сообщением об отправке или в карточке задания. Пока работу не проверили, её можно отозвать, и попытка не потратится. Новую работу бот примет по времени её отправки: если срок к тому моменту прошёл, она будет с опозданием.\n\n\
        Если приём закрылся, а по предмету открыта досдача, в карточке задания появится кнопка «{BUTTON_SUBMIT_MAKEUP}». Досдача засчитывается на минимальный балл, который задал преподаватель, и доступна, пока работа не принята на этот минимум. Попытки досдачи общие на все задания предмета: каждая отправка тратит одну, даже если досдачу отклонят, а отозванная до проверки досдача попытку возвращает.\n\n\
        Закрытое задание вместе с историей сдач можно найти в «{BUTTON_ARCHIVE}».\n\n\
        Задания всех предметов вашей группы появляются в «{BUTTON_ASSIGNMENTS}» сами: ссылку-приглашение другого предмета открывать не нужно."
    )
}

pub fn teacher_help() -> String {
    format!(
        "❓ Как вести предмет\n\n\
        Новое задание создаётся внутри предмета в «{BUTTON_COURSES}». Бот спросит текст, группы, если предмет читается нескольким группам, число попыток, шкалу оценивания, срок и возможность сдать с опозданием. Штраф за опоздание снижает балл работы либо вычитается из итога по предмету: способ выбирается вместе с допуском опозданий. Для штрафа укажите, сколько баллов снимать, за какой период и сколько таких периодов разрешить. Суммарное опоздание не может превышать {MAX_LATENESS_DAYS} дней.\n\n\
        После проверки условий сохраните черновик и при необходимости прикрепите файлы. На этом этапе задание доступно только преподавателям предмета. Студенты увидят его, когда вы нажмёте «{BUTTON_PUBLISH}».\n\n\
        Для проверки нажмите «{BUTTON_REVIEW}» и выберите, что разбирать: «{BUTTON_IN_ORDER}» — всю очередь от ранних работ к поздним, кнопка предмета — работы только этого предмета, «{BUTTON_REVIEW_LIST}» — любую работу вне очереди. После решения бот предложит следующую работу того же потока. Оставьте комментарий независимо от того, принимаете работу или отклоняете. Бот передаст студенту результат.\n\n\
        Кнопка «{BUTTON_RETURN_FOR_REWORK}» отклоняет работу и сразу возвращает студенту попытку, если приём по заданию ещё открыт. Напишите в комментарии, что исправить: о возврате попытки студент узнает из него.\n\n\
        Работы по предмету-песочнице в очередь не попадают: их список открывает «{BUTTON_SANDBOX}». Работу можно проверить по одной или ответить всем сразу кнопкой «{BUTTON_ACCEPT_ALL}» или «{BUTTON_REJECT_ALL}» с одним комментарием. Такое решение касается работ, отправленных до открытия списка. При принятии оценочные задания получают максимальный балл с учётом штрафа за опоздание.\n\n\
        Досдача включается на экране предмета кнопкой «🩹 Досдача»: укажите последний день досдачи и сколько досдач положено каждому студенту на весь предмет. Бот спросит, на сколько баллов засчитывать досдачу заданий каждой шкалы. Досдачи не попадают в общую очередь: их открывает кнопка досдач на экране «{BUTTON_REVIEW}». Досдачу можно только засчитать на этот балл или отклонить. Отклонённая досдача попытку не возвращает: добавить попытку студенту можно сразу после отклонения или в «{BUTTON_GRADEBOOK}».\n\n\
        Список студентов предмета открывает «{BUTTON_COURSES} → Предмет → {BUTTON_ROSTER}»: группы с числом студентов, а у каждого студента — сколько выданных его группе заданий принято. Ноль у группы значит, что из неё ещё никто не зарегистрировался по ссылке «{BUTTON_COURSE_INVITE}».\n\n\
        Файл Excel со всеми студентами и заданиями присылает «{BUTTON_COURSES} → Предмет → {BUTTON_GRADE_SHEET}»: каждая группа на своём листе. Это снимок на момент выгрузки, поэтому после новых проверок выгрузите ведомость заново.\n\n\
        Все сдачи студента по заданию собраны в карточке работы. Её открывает «{BUTTON_STUDENT_WORKS}» в задании или «{BUTTON_STUDENT_ASSIGNMENTS}» в карточке студента в «{BUTTON_GRADEBOOK}». У каждой сдачи видны статус, оценка, проверивший и начало комментария, полный текст присылает кнопка с номером сдачи. Дополнительные попытки выдаются с карточки работы кнопкой «{BUTTON_GRANT_ATTEMPTS}».\n\n\
        Кнопка «{BUTTON_STUDENT_CONTACT}» есть под работой и в «{BUTTON_COURSES} → Предмет → {BUTTON_GRADEBOOK} → Студент». Она сохраняет текущий шаг. Нажмите «{BUTTON_OPEN_TELEGRAM}», чтобы написать со своего личного аккаунта; доступность перехода зависит от Telegram. Если адрес изменился, нажмите «{BUTTON_REFRESH_CONTACT}».\n\n\
        Чтобы изменить условия, воспользуйтесь кнопкой «{BUTTON_EDIT_DATES}» в задании. Перенос срока также сдвигает конец приёма, поэтому перед сохранением сверьте новую дату. Команда /cancel во время настройки возвращает к предыдущему шагу. На первом шаге она завершает настройку."
    )
}

pub const CHOOSE_ACTION: &str = "Выберите действие:";
pub const ACTION_CANCELLED: &str = "Текущее действие отменено.";
pub const UNKNOWN_COMMAND: &str = "🤷 Такой команды нет. Все команды — /help.";
pub const UNKNOWN_COMMAND_IN_FLOW: &str =
    "🤷 Такой команды нет. Отменить текущее действие — /cancel, все команды — /help.";
pub const PRIVATE_CHATS_ONLY: &str = "Бот работает только в личных сообщениях.";
pub const ASSIGNMENT_BODY_HEADER: &str = "📄 Текст задания:";
pub const FIELD_NAME: &str = "Имя";
pub const FIELD_TITLE: &str = "Название";
pub const FIELD_BODY: &str = "Текст задания";
pub const FIELD_SUBMISSION: &str = "Работа";
pub const FIELD_COMMENT: &str = "Комментарий";

pub fn student_pending_line(pending: u32) -> String {
    format!("⏳ Ваших работ на проверке: {pending}")
}

pub fn review_queue_line(pending: u32) -> String {
    format!("⏳ Работ в очереди на проверку: {pending}")
}

pub fn home_sandbox_line(pending: u32) -> String {
    format!("🧪 Работ в песочнице: {pending}")
}

pub fn profile_header(name: &str, role: &str) -> String {
    format!("👤 Профиль\n\nИмя: {name}\nРоль: {role}")
}

pub fn profile_group(code: &str) -> String {
    format!("Группа: {code}")
}

pub fn profile_active_assignments(count: u32) -> String {
    format!("📚 Активных заданий: {count}")
}

pub fn profile_pending(count: u32) -> String {
    format!("⏳ Работ на проверке: {count}")
}

pub fn profile_courses(count: u32) -> String {
    format!("📘 Предметов: {count}")
}

pub fn profile_review_queue(count: u32) -> String {
    format!("⏳ Ждут проверки: {count}")
}

pub const STUDENT_QUEUE_HEADER: &str = "⏳ Ваши работы на проверке:";
pub const ASSIGNMENTS_HEADER: &str = "📚 Ваши задания:";
pub const NO_ASSIGNMENTS: &str = "📚 Опубликованных заданий пока нет.";
pub const ARCHIVE_HEADER: &str = "🗄 Архив заданий:";
pub const ARCHIVE_EMPTY: &str = "🗄 Архив заданий пока пуст.";
pub const PROGRESS_ACCEPTED: &str = "✅ принято";
pub const PROGRESS_PENDING: &str = "⏳ на проверке";
pub const PROGRESS_NOT_SUBMITTED: &str = "✍️ не сдано";
pub const FILES_ATTACHED_HEADER: &str = "📎 Вложения задания:";
pub const REVIEW_COMMENT_HEADER: &str = "💬 Комментарий преподавателя:";
pub const BUTTON_HISTORY: &str = "🕘 История сдач";
pub const BUTTON_SUBMIT: &str = "📤 Сдать работу";
pub const BUTTON_BACK_TO_ARCHIVE: &str = "⬅️ К архиву";
pub const BUTTON_BACK_TO_ASSIGNMENTS: &str = "⬅️ К списку заданий";
pub const BUTTON_BACK_TO_ASSIGNMENT: &str = "⬅️ К заданию";

pub fn queue_entry(subject: &str, title: &str, sent_at: &str, ahead: &str) -> String {
    format!("📘 {subject} · {title}\nотправлено {sent_at} · {ahead}")
}

pub fn subject_header(subject: &str) -> String {
    format!("📘 {subject}")
}

pub fn assignment_entry(
    title: &str,
    status: &str,
    until: &str,
    time_left: &str,
    closing: Option<&str>,
    makeup: Option<&str>,
    remaining: u16,
) -> String {
    let extra: String = [closing, makeup]
        .into_iter()
        .flatten()
        .map(|line| format!("\n{line}"))
        .collect();
    format!("{title}\n{status} · {until} ({time_left}){extra}\nосталось попыток: {remaining}")
}

pub fn closing_line(closes_at: &str) -> String {
    format!("{SUBMISSIONS_CLOSE_LABEL} {closes_at}")
}

pub fn archive_entry(title: &str, used: u16) -> String {
    format!("{title}\nиспользовано попыток: {used}")
}

pub fn assignment_card(
    subject: &str,
    title: &str,
    terms: &str,
    used: u16,
    allowed: u16,
    remaining: u16,
) -> String {
    format!(
        "📘 {subject}\n{title}\n{terms}\n🔁 Попытки: использовано {used}, доступно {allowed}, осталось {remaining}"
    )
}

pub fn pending_place(ahead: &str) -> String {
    format!("⏳ Работа на проверке.\n{ahead}")
}

pub fn attempt_line(number: u16, status: &str, grade: Option<&str>) -> String {
    let grade = grade.map(|grade| format!("\n{grade}")).unwrap_or_default();
    format!("Попытка {number}: {status}{grade}")
}

pub fn attempt(
    number: u16,
    status: &str,
    grade: Option<&str>,
    reviewer: Option<&str>,
    content: &str,
    comment: Option<&str>,
) -> String {
    let reviewer = reviewer
        .map(|name| format!("\n{}", reviewer_line(name)))
        .unwrap_or_default();
    let comment = comment
        .map(|comment| format!("\n\n{REVIEW_COMMENT_HEADER}\n{comment}"))
        .unwrap_or_default();
    format!(
        "{}{reviewer}\n\n{content}{comment}",
        attempt_line(number, status, grade)
    )
}

pub fn history_header(subject: &str, title: &str) -> String {
    format!("📘 {subject} · {title}\n🕘 История сдач: от новых к старым")
}

pub fn assignment_button(subject: &str, title: &str) -> String {
    format!("{subject} · {title}")
}

pub const SUBMISSION_HEADER: &str = "📤 Работа студента:";
pub const PREVIOUS_ATTEMPTS_INCOMPLETE: &str =
    "Не удалось показать все прошлые попытки. Откройте проверку ещё раз, чтобы повторить.";

pub fn earlier_attempts_hidden(shown: usize) -> String {
    format!("🕘 Ранние попытки скрыты. Ниже последние прошлые попытки: {shown}.")
}
pub const BUTTON_ACCEPT: &str = "✅ Принять";
pub const BUTTON_REJECT: &str = "❌ Отклонить";
pub const BUTTON_CHANGE_DECISION: &str = "↩️ Изменить решение";

pub fn review_button(pending: u32) -> String {
    format!("{BUTTON_REVIEW} ({pending})")
}

pub fn review_hub(queue: u32, makeups: u32) -> String {
    let makeups = match makeups {
        0 => String::new(),
        makeups => format!("\n🩹 Досдач: {makeups}"),
    };
    format!("✅ Проверка работ\n⏳ В очереди: {queue}{makeups}\n\nЧто проверять?")
}

pub const BUTTON_IN_ORDER: &str = "▶️ По порядку";
pub const BUTTON_REVIEW_LIST: &str = "📋 Списком";
pub const BUTTON_NEXT_REVIEW: &str = "▶️ Следующая";
pub const BUTTON_REVIEW_HUB: &str = "🗂 К выбору";
pub const BUTTON_BACK_TO_REVIEW_LIST: &str = "📋 К списку";
pub const BUTTON_RETURN_FOR_REWORK: &str = "🔁 На доработку";
pub const REVIEW_QUEUE_DONE: &str = "🎉 Работ на проверку больше нет.";
pub const REVIEW_LIST_CHOOSE: &str = "Откройте любую работу, чтобы проверить её вне очереди:";
pub const REWORK_DECISION: &str = "🔁 Решение: отклонить работу и вернуть студенту попытку. Он сможет отправить исправленную работу ещё раз. Напишите в комментарии, что исправить.";

pub fn queue_review_button(queue: u32) -> String {
    format!("{BUTTON_IN_ORDER} ({queue})")
}

pub fn subject_review_button(subject: &str, pending: u32) -> String {
    format!("📘 {subject} ({pending})")
}

pub fn subject_queue_empty(subject: &str) -> String {
    format!("🎉 Работ по предмету «{subject}» на проверку нет.")
}

pub fn queue_left(pending: Option<u32>) -> String {
    match pending {
        Some(0) => REVIEW_QUEUE_DONE.to_owned(),
        Some(pending) => format!("⏳ Осталось в очереди: {pending}"),
        None => "⏳ Продолжить разбор очереди:".to_owned(),
    }
}

pub fn subject_left(subject: &str, pending: Option<u32>) -> String {
    match pending {
        Some(pending) => format!("⏳ Осталось по предмету «{subject}»: {pending}"),
        None => format!("⏳ Продолжить разбор предмета «{subject}»:"),
    }
}

pub fn subject_done(subject: &str, rest: Option<u32>) -> String {
    let rest = match rest {
        Some(0) | None => String::new(),
        Some(rest) => format!("\n{}", review_queue_line(rest)),
    };
    format!("🎉 Работы по предмету «{subject}» закончились.{rest}")
}

pub const LAST_ATTEMPT_MARK: &str = " — последняя";

pub fn regular_attempt(number: u16, allowed: u16) -> String {
    let last = if number >= allowed {
        LAST_ATTEMPT_MARK
    } else {
        ""
    };
    format!("Попытка {number} из {allowed}{last}")
}

pub fn makeup_attempt(number: u16) -> String {
    format!("Попытка {number}")
}

pub fn attempt_returned(remaining: u16, allowed: u16) -> String {
    format!("🔁 Попытка возвращена: у студента осталось {remaining} из {allowed}.")
}

pub fn review_list_header(total: Option<u32>) -> String {
    match total {
        Some(total) => format!("📋 Очередь проверки\nРабот на проверке: {total}"),
        None => "📋 Очередь проверки".to_owned(),
    }
}

pub fn review_list_entry(student: &str, title: &str, subject: &str, sent_at: &str) -> String {
    format!("👤 {student} · {title}\n📘 {subject} · отправлено {sent_at}")
}

pub fn makeup_review_button(makeups: u32) -> String {
    format!("🩹 Досдачи ({makeups})")
}

pub const MAKEUP_QUEUE_EMPTY: &str = "🎉 Досдач на проверку пока нет.";
pub const MAKEUP_QUEUE_DONE: &str = "🎉 Досдач на проверку больше нет.";
pub const BUTTON_ACCEPT_MAKEUP: &str = "✅ Зачесть";
pub const BUTTON_NEXT_MAKEUP: &str = "🩹 Следующая досдача";
pub const BUTTON_GRANT_MAKEUP: &str = "➕ Добавить попытку досдачи";
pub const REVIEW_MAKEUP_WITHDRAWN: &str = "Решение не сохранено: у задания сняли условия досдачи. Ниже обновлённая карточка: эту досдачу можно только отклонить.";

pub fn accept_makeup_button(credit: u16) -> String {
    format!("{BUTTON_ACCEPT_MAKEUP} на {credit}")
}

pub fn makeup_review_line(terms: Option<MakeupTerms>, grading: Grading) -> String {
    match (terms, grading.max_score()) {
        (Some(MakeupTerms::Credit(credit)), Some(max_score)) => format!(
            "{MAKEUP_MARK}: засчитывается на {} из {max_score}",
            credit.get()
        ),
        (Some(MakeupTerms::PassFail), None) => format!("{MAKEUP_MARK}: засчитывается зачётом"),
        _ => format!("{MAKEUP_MARK}: условия досдачи сняты, её можно только отклонить"),
    }
}

pub fn review_makeup_attempts(remaining: u16, allowed: u16) -> String {
    format!("Осталось попыток досдачи у студента: {remaining} из {allowed}")
}

pub fn makeups_left(makeups: u32) -> String {
    match makeups {
        0 => MAKEUP_QUEUE_DONE.to_owned(),
        _ => makeup_queue_line(makeups),
    }
}

pub const MAKEUP_ATTEMPT_GRANTED: &str = "➕ Попытка досдачи добавлена.";
pub const MAKEUP_GRANT_UNAVAILABLE: &str =
    "Досдача по предмету закончилась или выключена: добавить попытку нельзя.";

pub fn makeup_queue_line(makeups: u32) -> String {
    format!("🩹 Досдач на проверку: {makeups}")
}

pub fn review_summary(
    subject: &str,
    title: &str,
    student: &str,
    group: &str,
    attempt: &str,
    sent_at: &str,
) -> String {
    format!(
        "📘 {subject} · {title}\n👤 Студент: {student}\n👥 Группа: {group}\n🔁 {attempt}\n🕒 Отправлено: {sent_at}"
    )
}

pub fn late_submission_line(late: LatePenalty, max_score: u16) -> String {
    let points = late.points();
    match late.deducted_from() {
        DeductedFrom::WorkScore => format!(
            "⏳ Сдана с опозданием: штраф −{points} снижает балл работы, максимум {} из {max_score}",
            Grade::new(max_score, max_score, Some(late)).work_score()
        ),
        DeductedFrom::CourseTotal => format!(
            "⏳ Сдана с опозданием: штраф −{points} вычитается из итога по предмету, балл работы не снижает"
        ),
    }
}

pub fn review_decision(
    decision: ReviewDecision,
    kind: SubmissionKind,
    grade: Option<Grade>,
) -> String {
    let decision = match decision {
        ReviewDecision::Accept => "✅ Решение: принять работу.",
        ReviewDecision::Reject => "❌ Решение: отклонить работу.",
    };
    match grade_line(kind, grade) {
        Some(line) => format!("{decision}\n{line}"),
        None => decision.to_owned(),
    }
}

pub fn previous_attempt(number: u16, status: &str, content: &str, comment: Option<&str>) -> String {
    let comment = comment
        .map(|comment| format!("\n💬 {comment}"))
        .unwrap_or_default();
    format!("🕘 Попытка {number}: {status}\n{content}{comment}")
}

pub fn score_prompt(max_score: u16) -> String {
    format!("Введите целое число от 0 до {max_score}.")
}

pub const SANDBOX_EMPTY: &str = "🧪 В песочнице нет работ на проверке.";
pub const SANDBOX_CHOOSE: &str = "Откройте работу или примите решение сразу по всем:";
pub const SANDBOX_NOTHING_TO_DECIDE: &str =
    "В песочнице не осталось работ, отправленных до открытия этого списка: их уже проверили.";
pub const BUTTON_ACCEPT_ALL: &str = "✅ Принять все";
pub const BUTTON_REJECT_ALL: &str = "❌ Отклонить все";

pub fn sandbox_header(total: Option<u32>) -> String {
    match total {
        Some(total) => format!("{BUTTON_SANDBOX}\nРабот на проверке: {total}"),
        None => BUTTON_SANDBOX.to_owned(),
    }
}

pub fn sandbox_entry(student: &str, title: &str, sent_at: &str, kind: SubmissionKind) -> String {
    let kind = grade_line(kind, None)
        .map(|line| format!("\n{line}"))
        .unwrap_or_default();
    format!("👤 {student} · {title}\nотправлено {sent_at}{kind}")
}

pub fn pending_submission_button(student: &str, title: &str) -> String {
    format!("👤 {student} · {title}")
}

pub const BULK_ACCEPT_SCORES: &str = "Оценочные задания получат максимальный балл с учётом штрафа за опоздание, а досдачи — засчитываемый балл досдачи, а не максимум.";

pub fn bulk_review_prompt(decision: ReviewDecision, count: u32) -> String {
    let question = match decision {
        ReviewDecision::Accept => format!(
            "Принять все работы в песочнице, отправленные до открытия этого списка: {count}? {BULK_ACCEPT_SCORES} Принятую обычную работу студент пересдать не сможет."
        ),
        ReviewDecision::Reject => format!(
            "Отклонить все работы в песочнице, отправленные до открытия этого списка: {count}? Каждое отклонение тратит одну попытку студента."
        ),
    };
    format!("{question}\n\nНапишите один комментарий для всех студентов:")
}

pub fn bulk_review_saved(decision: ReviewDecision, count: usize) -> String {
    let outcome = match decision {
        ReviewDecision::Accept => "✅ Принято",
        ReviewDecision::Reject => "❌ Отклонено",
    };
    format!(
        "{outcome} работ в песочнице: {count}. Студенты получат результат вместе с вашим комментарием."
    )
}

pub const NO_COURSES: &str = "📘 У вас пока нет предметов.";
pub const CHOOSE_COURSE: &str = "📘 Выберите предмет:";
pub const COURSE_IS_CLOSED: &str = "🏁 Предмет завершён: новые задания, досдача и ссылка закрыты.";
pub const CHOOSE_CLOSED_COURSE: &str = "🏁 Завершённые предметы:";
pub const NO_CLOSED_COURSES: &str = "🏁 Завершённых предметов нет.";
pub const NO_COURSE_ASSIGNMENTS: &str = "По этому предмету пока нет заданий.";
pub const COURSE_ASSIGNMENTS_HEADER: &str = "Задания по предмету:";
pub const CHOOSE_ASSIGNMENT: &str = "Выберите задание или создайте новое:";
pub const ASSIGNMENT_PUBLISHED: &str = "🚀 Задание опубликовано.";
pub const ASSIGNMENT_ARCHIVED: &str = "📦 Задание архивировано.";
pub const BUTTON_CREATE_ASSIGNMENT: &str = "➕ Создать задание";
pub const BUTTON_GRADEBOOK: &str = "📊 Оценки";
pub const BUTTON_ROSTER: &str = "📋 Студенты";
pub const BUTTON_COURSE_INVITE: &str = "🔗 Ссылка для студентов";
pub const BUTTON_BACK_TO_COURSES: &str = "⬅️ К списку предметов";
pub const BUTTON_BACK_TO_COURSE: &str = "⬅️ К предмету";
pub const BUTTON_BACK_TO_COURSE_ASSIGNMENTS: &str = "⬅️ К заданиям предмета";
pub const BUTTON_PUBLISH: &str = "🚀 Опубликовать";
pub const BUTTON_PUBLISH_AGAIN: &str = "🚀 Опубликовать снова";
pub const BUTTON_ARCHIVE_ASSIGNMENT: &str = "📦 Архивировать";
pub const BUTTON_FILES: &str = "📎 Вложения";
pub const BUTTON_GRANT_ATTEMPTS: &str = "🎁 Выдать попытки";
pub const BUTTON_STUDENT_WORKS: &str = "👥 Работы студентов";
pub const BUTTON_STUDENT_ASSIGNMENTS: &str = "🕘 Сдачи по заданиям";
pub const BUTTON_REVIEW_FROM_HISTORY: &str = "▶️ Проверить";
pub const BUTTON_FIRST_PAGE: &str = "⏮ К первой странице";
pub const BUTTON_BACK_TO_GRADES: &str = "⬅️ К оценкам студента";
pub const STUDENT_WORK_EMPTY: &str = "Сдач по заданию пока нет.";
pub const STUDENT_WORK_PAGE_EMPTY: &str = "На этой странице сдач нет.";
pub const COUNTED_MARK: &str = "⭐ в ведомости";
pub const STUDENT_ASSIGNMENTS_EMPTY: &str = "Группе студента пока не выдано ни одного задания.";

pub fn all_submissions_button(count: u16) -> String {
    format!("🕘 Все сдачи ({count})")
}

pub fn attempt_button(number: u16) -> String {
    format!("№{number}")
}

pub fn student_work_header(
    subject: &str,
    title: &str,
    student: &str,
    group: &str,
    used: u16,
    allowed: u16,
) -> String {
    format!(
        "📘 {subject} · {title}\n👤 {student} · 👥 {group}\n🔁 Попытки: использовано {used} из {allowed}"
    )
}

pub fn student_work_row(number: u16, status: &str, sent_at: &str) -> String {
    format!("№{number} · {status} · {sent_at}")
}

pub fn withdrawn_row(number: u16, withdrawn_at: &str) -> String {
    format!("№{number} · {}", withdrawn_status(withdrawn_at))
}

pub fn review_line(reviewer: Option<&str>, comment: Option<&str>) -> Option<String> {
    match (reviewer, comment) {
        (Some(reviewer), Some(comment)) => Some(format!("🧑‍🏫 {reviewer} · 💬 {comment}")),
        (Some(reviewer), None) => Some(format!("🧑‍🏫 {reviewer}")),
        (None, Some(comment)) => Some(format!("💬 {comment}")),
        (None, None) => None,
    }
}

pub fn teacher_attempt_header(subject: &str, title: &str, student: &str) -> String {
    format!("📘 {subject} · {title}\n👤 {student}")
}

pub fn student_assignments_header(student: &str) -> String {
    format!("{BUTTON_STUDENT_ASSIGNMENTS}\n👤 {student}")
}

pub fn student_assignment_entry(
    status: AssignmentStatus,
    title: &str,
    submissions: u16,
    marks: &str,
) -> String {
    format!(
        "{} {title} · сдач: {submissions}{marks}",
        assignment_status_icon(status)
    )
}

pub fn student_assignment_button(status: AssignmentStatus, title: &str) -> String {
    format!("{} {title}", assignment_status_icon(status))
}
pub const BUTTON_MAKEUP_OFF: &str = "🩹 Досдача: выключена";

pub fn makeup_button(until: &str, attempts: u16) -> String {
    format!("🩹 Досдача {until} · {}", attempts_count(attempts))
}

fn attempts_count(value: u16) -> String {
    format!(
        "{value} {}",
        plural(u32::from(value), "попытка", "попытки", "попыток")
    )
}

pub const MAKEUP_DATE_QUESTION: &str =
    "До какого числа принимать досдачи по предмету? После этой даты досдать работу нельзя.";
pub const MAKEUP_SUMMARY_HEADER: &str = "Проверьте настройки досдачи и сохраните:";
pub const MAKEUP_NEW_POOL: &str =
    "ℹ️ Включение начинает новый пул: прежние досдачи и добавленные попытки не учитываются.";
pub const MAKEUP_WILL_BE_DISABLED: &str =
    "⛔ Досдача будет выключена: новые досдачи не принимаются, отправленные останутся на проверке.";
pub const MAKEUP_ENDED_BEFORE_SAVE: &str = "⚠️ Досдача закончилась, пока форма была открыта, и ничего не сохранено. Сохранение теперь включит её заново: выберите новую дату окончания и сохраните ещё раз.";
pub const MAKEUP_SAVED: &str = "🩹 Настройки досдачи сохранены.";
pub const MAKEUP_DISCARDED: &str = "Настройки досдачи не сохранены.";
pub const MAKEUP_CONFLICT: &str = "Сохранение отменено: настройки досдачи изменил другой преподаватель. Ваши изменения не записаны. Актуальное состояние — на кнопке досдачи ниже.";
pub const BUTTON_SAVE_MAKEUP: &str = "💾 Сохранить";
pub const BUTTON_DISABLE_MAKEUP: &str = "⛔ Выключить досдачу";
pub const BUTTON_KEEP_MAKEUP: &str = "↩️ Не выключать досдачу";
pub const BUTTON_CANCEL_MAKEUP: &str = "✖️ Отменить";
pub const BUTTON_NO_MAKEUP: &str = "Без досдачи";
pub const BUTTON_OFFER_MAKEUP: &str = "Принимать досдачу";

pub fn makeup_attempts_question() -> String {
    format!(
        "Сколько досдач положено каждому студенту на весь предмет? Каждая отправленная досдача тратит попытку, даже если её отклонят. Можно ввести число от 1 до {MAX_MAKEUP_ATTEMPTS}."
    )
}

pub fn makeup_until_out_of_range(max_days: i64) -> String {
    format!("Выберите дату в будущем, не дальше чем через {max_days} дней.")
}

pub fn scale_name(grading: Grading) -> String {
    match grading.max_score() {
        Some(max_score) => format!("на {}", points(max_score)),
        None => "«зачёт/незачёт»".to_owned(),
    }
}

pub fn makeup_scale_question(
    grading: Grading,
    count: usize,
    titles: &[&str],
    hidden: usize,
) -> String {
    let mut lines = vec![format!(
        "Задания {} без условий досдачи: {count}.",
        scale_name(grading)
    )];
    lines.extend(titles.iter().map(|title| format!("• {title}")));
    if hidden > 0 {
        lines.push(format!("• … и ещё {hidden}"));
    }
    lines.push(match grading.max_score() {
        Some(max_score) => format!(
            "На сколько баллов засчитывать их досдачу? Можно ввести число от 1 до {max_score}."
        ),
        None => "Принимать их досдачу?".to_owned(),
    });
    lines.join("\n")
}

pub fn makeup_answer(terms: MakeupTerms, grading: Grading) -> String {
    match (terms, grading.max_score()) {
        (MakeupTerms::Credit(credit), Some(max_score)) => {
            format!("засчитывать на {} из {max_score}", credit.get())
        }
        (MakeupTerms::Credit(credit), None) => format!("засчитывать на {}", credit.get()),
        (MakeupTerms::PassFail, _) => "принимать досдачу".to_owned(),
        (MakeupTerms::NotOffered, _) => "без досдачи".to_owned(),
    }
}

pub fn makeup_scale_answer(grading: Grading, count: usize, answer: &str) -> String {
    format!("Задания {} ({count}): {answer}.", scale_name(grading))
}

pub fn makeup_until_line(until: &str) -> String {
    format!("{MAKEUP_MARK} {until}")
}

pub fn makeup_ended_line(until: &str) -> String {
    format!("Прошлая досдача по предмету шла {until} и закончилась")
}

pub fn makeup_attempts_line(attempts: u16) -> String {
    format!("🔁 Попыток досдачи на студента: {attempts}")
}

pub fn makeup_date_button(until: &str) -> String {
    format!("📅 Досдача {until}")
}

pub fn makeup_attempts_button(attempts: u16) -> String {
    format!("🔁 Попыток: {attempts}")
}

pub fn makeup_terms_question(grading: Grading) -> String {
    let question = match grading.max_score() {
        Some(max_score) => format!("На сколько баллов из {max_score} засчитывать досдачу?"),
        None => "Принимать досдачу этого задания?".to_owned(),
    };
    format!(
        "Если студент не сдаст работу до закрытия приёма, он сможет досдать её до конца досдачи по предмету. {question}"
    )
}

pub fn makeup_terms_line(terms: Option<MakeupTerms>, grading: Grading) -> String {
    let terms = terms.map_or_else(
        || "не решено".to_owned(),
        |terms| makeup_answer(terms, grading),
    );
    format!("{MAKEUP_MARK}: {terms}")
}

pub fn makeup_hint_button(credit: u16) -> String {
    format!("{credit} — как у других заданий")
}

pub const BUTTON_SUBMIT_MAKEUP: &str = "📤 Сдать досдачу";
pub const MAKEUP_ATTEMPTS_EXHAUSTED: &str =
    "Попытки досдачи по предмету закончились. Добавить попытку может преподаватель предмета.";

pub fn makeup_offer(until: &str, terms: &str) -> String {
    format!("{MAKEUP_MARK} {until}: {terms}.")
}

pub fn makeup_credit_text(credit: Option<(u16, u16)>) -> String {
    match credit {
        Some((credit, max_score)) => format!("засчитывается на {credit} из {max_score}"),
        None => "засчитывается зачётом".to_owned(),
    }
}

pub fn card_makeup_attempts(remaining: u16, allowed: u16) -> String {
    format!("Осталось попыток досдачи по предмету: {remaining} из {allowed}.")
}

fn makeup_spend(remaining: u16) -> String {
    match remaining {
        1 => "последнюю попытку досдачи по предмету".to_owned(),
        _ => format!("одну из {remaining} оставшихся попыток досдачи по предмету"),
    }
}

pub fn makeup_prompt(terms: &str, remaining: u16) -> String {
    format!(
        "Это досдача: она {terms} и потратит {}.\n\n{SUBMISSION_PROMPT}",
        makeup_spend(remaining)
    )
}

pub fn closed_submission_prompt(closed_since: &str) -> String {
    format!(
        "{CLOSED_ON} {closed_since}. Если вы отправили работу до закрытия, бот её примет. Новую работу отправить уже нельзя."
    )
}

pub fn closed_makeup_prompt(terms: &str, remaining: u16, closed_since: &str) -> String {
    format!(
        "Досдача по предмету закрыта {closed_since}. Если вы отправили работу до этого, бот примет её досдачей: она {terms} и потратит {}. Новую работу отправить уже нельзя.",
        makeup_spend(remaining)
    )
}

pub const BUTTON_WITHDRAW: &str = "↩️ Отозвать";
pub const BUTTON_CONFIRM_WITHDRAWAL: &str = "Отозвать";
pub const BUTTON_KEEP_SUBMISSION: &str = "Не отзывать";
pub const WITHDRAWAL_HINT: &str =
    "Ошиблись в оформлении? Пока работу не проверили, её можно отозвать — попытка не потратится.";
pub const WITHDRAWN: &str = "↩️ Работа отозвана, попытка не потрачена.";

pub fn withdrawal_confirmation(subject: &str, title: &str, resubmission: &str) -> String {
    format!("↩️ Отозвать работу? Попытка не потратится.\n📘 {subject} · {title}\n\n{resubmission}")
}

pub fn resubmit_until(until: &str) -> String {
    format!("Сдать заново можно {until}.")
}

pub fn resubmit_on_time_or_late(deadline: &str, closes: &str) -> String {
    format!("Сдать заново без опоздания можно {deadline}, с опозданием — {closes}.")
}

pub fn resubmit_late(closes: &str) -> String {
    format!("Срок уже прошёл: новая сдача будет с опозданием. Приём открыт {closes}.")
}

pub fn resubmit_as_makeup(until: &str, terms: &str, remaining: u16) -> String {
    format!(
        "Обычный приём закрыт: сдать заново можно только досдачей {until}. Она {terms} и потратит {}.",
        makeup_spend(remaining)
    )
}

pub fn resubmission_refused(reason: &str) -> String {
    format!("⚠️ После отзыва сдать работу заново будет нельзя. {reason}")
}

pub fn withdrawn_status(moment: &str) -> String {
    format!("↩️ отозвана {moment}")
}

pub fn makeup_queued(remaining: u16) -> String {
    format!(
        "✅ Досдача в очереди на проверку. Осталось попыток досдачи по предмету: {remaining}. После проверки бот сообщит результат отдельным сообщением."
    )
}

pub fn gradebook_makeup_attempts(remaining: u16, allowed: u16) -> String {
    format!("{MAKEUP_MARK}: осталось попыток {remaining} из {allowed}")
}

pub fn course_button(subject: &str, group: &str) -> String {
    format!("📘 {group} · {subject}")
}

pub fn course_groups_button(subject: &str, groups: usize) -> String {
    format!(
        "📘 {subject} · {groups} {}",
        plural(
            u32::try_from(groups).unwrap_or(u32::MAX),
            "группа",
            "группы",
            "групп"
        )
    )
}

pub fn course_header(subject: &str, codes: &[&str]) -> String {
    format!("📘 {subject}\n{}", groups_line(codes))
}

pub fn course_assignment_entry(title: &str, status: &str, deadline: &str) -> String {
    format!("{title} · {status}\n⏰ {deadline}")
}

pub fn course_assignment_button(status_icon: &str, title: &str) -> String {
    format!("{status_icon} {title}")
}

pub fn published_line(at: &str) -> String {
    format!("🚀 Опубликовано: {at}")
}

pub fn teacher_assignment_card(
    title: &str,
    status: &str,
    groups: Option<&str>,
    terms: &str,
    attempts: u16,
    published: Option<&str>,
    body: &str,
) -> String {
    let groups = groups.map(|line| format!("\n{line}")).unwrap_or_default();
    let published = published
        .map(|line| format!("\n{line}"))
        .unwrap_or_default();
    format!(
        "{title}\n\nСтатус: {status}{groups}{terms}\n🔁 Попыток: {attempts}{published}\n\n{ASSIGNMENT_BODY_HEADER}\n{body}"
    )
}

pub const ASSIGNMENT_GROUPS_QUESTION: &str =
    "Каким группам выдать задание? Снимите отметку с лишних групп и нажмите «Продолжить».";
pub const ASSIGNMENT_GROUPS_REQUIRED: &str =
    "Отметьте хотя бы одну группу: задание нужно выдать кому-то из потока.";
pub const BUTTON_GROUPS_DONE: &str = "➡️ Продолжить";

pub fn group_choice_button(code: &str, selected: bool) -> String {
    checkbox_button(code, selected)
}

pub fn subject_choice_button(name: &str, selected: bool) -> String {
    checkbox_button(name, selected)
}

fn checkbox_button(label: &str, selected: bool) -> String {
    let mark = if selected { "☑️" } else { "⬜" };
    format!("{mark} {label}")
}

pub const BUTTON_OTHER_AMOUNT: &str = "✍️ Другое число";
pub const BUTTON_OTHER_MAX_SCORE: &str = "✍️ Другой максимум";
pub const BUTTON_PASS_FAIL: &str = "⏭ Без баллов, зачёт/незачёт";
pub const BUTTON_CALENDAR: &str = "🗓 Выбрать дату";
pub const BUTTON_MANUAL: &str = "✍️ Ввести вручную";
pub const BUTTON_OTHER_PERIODS: &str = "Другое число периодов";
pub const BUTTON_APPLY_PERIODS: &str = "Применить число периодов";
pub const BUTTON_POLICY_WORK_SCORE: &str = "После срока: штраф в балл работы";
pub const BUTTON_POLICY_COURSE_TOTAL: &str = "После срока: штраф в итог";
pub const BUTTON_POLICY_STRICT: &str = "После срока: не принимать";
pub const PRESET_WEEK: &str = "Через неделю";
pub const PRESET_TWO_WEEKS: &str = "Через 2 недели";
pub const PRESET_MONTH: &str = "Через месяц";
pub const PRESET_WEEK_AFTER: &str = "Неделя после срока";
pub const PRESET_TWO_WEEKS_AFTER: &str = "2 недели после срока";
pub const PRESET_MONTH_AFTER: &str = "Месяц после срока";
pub const MONTHS: [&str; 12] = [
    "Январь",
    "Февраль",
    "Март",
    "Апрель",
    "Май",
    "Июнь",
    "Июль",
    "Август",
    "Сентябрь",
    "Октябрь",
    "Ноябрь",
    "Декабрь",
];
pub const WEEKDAYS: [&str; 7] = ["Пн", "Вт", "Ср", "Чт", "Пт", "Сб", "Вс"];

pub fn attempts_prompt(max: u16) -> String {
    format!("Введите количество попыток от 1 до {max}.")
}

pub fn max_score_prompt(max: u16) -> String {
    format!("Введите максимальный балл от 1 до {max}.")
}

pub fn scale_button(max_score: u16) -> String {
    format!("{max_score}-балльная")
}

pub fn penalty_button(points: u16) -> String {
    format!("На {}", self::points(points))
}

pub fn period_button(period_days: u16) -> String {
    format!("Изменить период: {period_days} дн.")
}

pub fn period_days_button(days: u16) -> String {
    format!("{days} {}", plural(u32::from(days), "день", "дня", "дней"))
}

pub fn period_summary(period_days: u16) -> String {
    format!("{PERIOD_LABEL} {period_days} дн.")
}

pub fn until(moment: &str) -> String {
    format!("до {moment}")
}

pub fn since(moment: &str) -> String {
    format!("с {moment}")
}

pub fn end_of_day(date: &str) -> String {
    format!("конца дня {date}")
}

pub fn date_preset(label: &str, date: &str) -> String {
    format!("📅 {label} · {date}")
}

pub fn periods_option(duration: &str, until: &str) -> String {
    format!("{duration} · до {until}")
}

pub fn penalty_step(question: &str, period_days: u16) -> String {
    format!(
        "{question}\nНовый штраф начисляется с началом каждого периода в {period_days} дн. Введите его размер целым числом от 1 до {MAX_PENALTY_PER_PERIOD} баллов:"
    )
}

pub fn duration_confirmation(selected: &str, duration: &str, closing: &str) -> String {
    format!(
        "Запрошен приём {selected}. После округления вверх до целых периодов длительность опоздания будет {duration}.\n{SUBMISSIONS_CLOSE_LABEL} {closing}. Применить рассчитанную дату?"
    )
}

pub const FILE_PROMPT: &str = "Пришлите файл или фотографию.";
pub const FILE_ADDED: &str = "Вложение добавлено.";
pub const FILE_DELETED: &str = "Вложение удалено.";
pub const NO_FILES: &str = "Вложений нет.";
pub const FILES_HEADER: &str = "Вложения задания:";
pub const BUTTON_ADD_FILE: &str = "📎 Добавить вложение";
pub const BUTTON_FINISH_CREATION: &str = "✅ Завершить создание";
pub const BUTTON_DELETE: &str = "🗑 Удалить";
pub const BUTTON_CANCEL: &str = "↩️ Отмена";

pub fn file_entry(position: u64, filename: &str, size: &str) -> String {
    format!("{position}. {filename} · {size}")
}

pub fn file_button(filename: &str) -> String {
    format!("📄 {filename}")
}

pub fn files_used(used: usize, max: usize) -> String {
    format!("Использовано: {used} из {max}.")
}

pub const NO_STUDENTS: &str = "В группе пока нет студентов.";
pub const STUDENTS_HEADER: &str = "👥 Студенты группы:";
pub const STUDENT_PENDING_MARK: &str = " · ⏳ сдача на проверке";
pub const STUDENT_ACCEPTED_MARK: &str = " · ✅ работа принята";
pub const CHOOSE_STUDENT_PROMPT: &str = "Выберите студента:";
pub const EXTRA_ATTEMPTS_QUESTION: &str = "Сколько дополнительных попыток выдать?";
pub const GRADEBOOK_CHOOSE_STUDENT: &str = "📊 Оценки по предмету. Выберите студента:";
pub const GRADEBOOK_CHOOSE_GROUP: &str = "📊 Оценки по предмету. Выберите группу:";

pub fn group_button(code: &str) -> String {
    format!("👥 {code}")
}

pub fn group_student(code: &str, name: &str) -> String {
    format!("{code} · {name}")
}

pub fn roster_header(subject: &str) -> String {
    format!("📘 {subject}\n{BUTTON_ROSTER}")
}

pub fn roster_group_header(code: &str, size: u32) -> String {
    format!(
        "👥 {code} · {size} {}",
        plural(size, "студент", "студента", "студентов")
    )
}

pub fn roster_student(position: u32, name: &str, accepted: u32, issued: u32) -> String {
    if issued == 0 {
        return format!("{position}. {name}");
    }
    format!("{position}. {name} — сдано {accepted} из {issued}")
}

pub const NO_SCORED_ASSIGNMENTS: &str = "По этому предмету пока нет оценочных заданий.";
pub const BUTTON_BACK_TO_STUDENTS: &str = "⬅️ К студентам группы";

pub fn student_entry(name: &str, used: u16, extra: u16, marks: &str) -> String {
    format!("{name} · использовано {used} · дополнительных {extra}{marks}")
}

pub fn student_button(name: &str) -> String {
    format!("👤 {name}")
}

pub fn attempts_granted(amount: u16, total: u16) -> String {
    format!("🎁 Добавлено попыток: {amount}. Всего дополнительных: {total}.")
}

pub fn grades_header(
    name: &str,
    work_total: u32,
    penalty_total: u32,
    total: i64,
    max_total: u32,
) -> String {
    if penalty_total == 0 {
        return format!("👤 {name}\n🏅 Итого: {total} из {max_total}");
    }
    format!(
        "👤 {name}\n📚 Сумма работ: {work_total}\n⏳ Штрафы за опоздание: −{penalty_total}\n🏅 Итого: {total} из {max_total}"
    )
}

pub fn grade_entry(
    title: &str,
    score: &str,
    max_score: u16,
    course_total_penalty: u16,
    makeup: bool,
) -> String {
    let penalty = if course_total_penalty > 0 {
        format!(" · штраф −{course_total_penalty} в итог")
    } else {
        String::new()
    };
    let makeup = if makeup {
        format!(" · {MAKEUP_MARK}")
    } else {
        String::new()
    };
    format!("{title} · {score} из {max_score}{penalty}{makeup}")
}

pub const INVITE_ROTATED: &str = "♻️ Прежняя ссылка больше не работает.";
pub const BUTTON_ROTATE_INVITE: &str = "♻️ Перевыпустить ссылку";
pub const BUTTON_CONFIRM_ROTATE: &str = "♻️ Перевыпустить";

pub fn invite_header(subject: &str, codes: &[&str]) -> String {
    format!(
        "🔗 Ссылка для регистрации на предмет «{subject}».\n{}",
        groups_line(codes)
    )
}

pub const BUTTON_PREVIOUS_PAGE: &str = "◀️ Назад";
pub const BUTTON_NEXT_PAGE: &str = "Вперёд ▶️";

pub fn submission_status(status: SubmissionStatus) -> &'static str {
    match status {
        SubmissionStatus::PendingReview => "⏳ на проверке",
        SubmissionStatus::Accepted => "✅ принята",
        SubmissionStatus::Rejected => "❌ отклонена",
        SubmissionStatus::Withdrawn => "↩️ отозвана",
    }
}

pub fn assignment_status(status: AssignmentStatus) -> &'static str {
    match status {
        AssignmentStatus::Draft => "⚪️ черновик",
        AssignmentStatus::Published => "🟢 опубликовано",
        AssignmentStatus::Archived => "📦 архив",
    }
}

pub fn assignment_status_icon(status: AssignmentStatus) -> &'static str {
    match status {
        AssignmentStatus::Draft => "⚪️",
        AssignmentStatus::Published => "🟢",
        AssignmentStatus::Archived => "📦",
    }
}

pub fn role_name(role: Role) -> &'static str {
    match role {
        Role::Student { .. } => "🎓 студент",
        Role::Teacher => "👨‍🏫 преподаватель",
        Role::Admin => "🛠 администратор",
    }
}

pub const REVIEW_ACCEPTED: &str = "✅ Работа принята.";
pub const REVIEW_REJECTED: &str = "❌ Работа отклонена.";

pub fn review_notification(
    verdict: &str,
    subject: &str,
    title: &str,
    kind: SubmissionKind,
    grade: Option<Grade>,
    reviewer: &str,
    comment: &str,
) -> String {
    let grade = grade_line(kind, grade)
        .map(|line| format!("\n{line}"))
        .unwrap_or_default();
    format!(
        "{verdict}\n📘 Предмет: {subject}\n📚 Задание: {title}{grade}\n{}\n\n{REVIEW_COMMENT_HEADER}\n{comment}",
        reviewer_line(reviewer)
    )
}

pub fn reviewer_line(name: &str) -> String {
    format!("🧑‍🏫 Преподаватель: {name}")
}

pub const MAKEUP_MARK: &str = "🩹 Досдача";

pub fn grade_line(kind: SubmissionKind, grade: Option<Grade>) -> Option<String> {
    match (kind, grade) {
        (SubmissionKind::Regular, None) => None,
        (SubmissionKind::Regular, Some(grade)) => Some(regular_grade_line(grade)),
        (SubmissionKind::Makeup, Some(grade)) => Some(format!(
            "{MAKEUP_MARK} засчитана: {} из {}",
            grade.work_score(),
            grade.max_score()
        )),
        (SubmissionKind::Makeup, None) => Some(MAKEUP_MARK.to_owned()),
    }
}

fn regular_grade_line(grade: Grade) -> String {
    let max_score = grade.max_score();
    match grade.late() {
        None => format!("🏅 Балл: {} из {max_score}", grade.work_score()),
        Some(late) if late.deducted_from() == DeductedFrom::WorkScore => {
            let (raw_score, points, work_score) =
                (grade.raw_score(), late.points(), grade.work_score());
            if raw_score < points {
                format!(
                    "🏅 Балл: {raw_score} − {points} → {work_score} из {max_score} (штраф за опоздание больше балла, балл не ниже нуля)"
                )
            } else {
                format!(
                    "🏅 Балл: {raw_score} − {points} = {work_score} из {max_score} (штраф за опоздание)"
                )
            }
        }
        Some(late) => format!(
            "🏅 Балл: {} из {max_score} (штраф за опоздание −{} вычитается из итога по предмету)",
            grade.work_score(),
            late.points(),
        ),
    }
}

pub fn deadline_left(deadline: DateTime<Utc>, now: DateTime<Utc>) -> String {
    let left = deadline - now;
    if left <= TimeDelta::zero() {
        return DEADLINE_PASSED.to_owned();
    }
    let days = left.num_days();
    let hours = left.num_hours() % 24;
    if days > 0 {
        format!("осталось {days} д {hours} ч")
    } else if left.num_hours() > 0 {
        format!("осталось {} ч", left.num_hours())
    } else {
        format!("осталось {} мин", left.num_minutes().max(1))
    }
}

pub fn format_file_size(size_bytes: u64) -> String {
    let kibibytes = size_bytes as f64 / 1024.0;
    if size_bytes < 1024 {
        format!("{size_bytes} Б")
    } else if kibibytes < 1023.95 {
        format!("{kibibytes:.1} КиБ")
    } else {
        format!("{:.1} МиБ", kibibytes / 1024.0)
    }
}

#[cfg(test)]
mod tests {
    use std::fmt::Display;

    use super::*;
    use crate::domain::{LatePenalty, LatePolicy};
    use crate::test_support::t0;

    fn out_of(score: impl Display, max_score: impl Display) -> String {
        format!("{score} из {max_score}")
    }

    #[test]
    fn a_reviewed_attempt_names_the_reviewer_before_the_submission() {
        let text = attempt(
            1,
            "status",
            None,
            Some("Мария Петровна"),
            "pull/1",
            Some("Ок"),
        );

        let reviewer = text.find(&reviewer_line("Мария Петровна")).unwrap();
        assert!(reviewer < text.find("pull/1").unwrap(), "{text}");
    }

    #[test]
    fn an_attempt_without_a_reviewer_has_no_reviewer_line() {
        let named = attempt(1, "status", None, Some("Мария Петровна"), "pull/1", None);
        let line = format!("\n{}", reviewer_line("Мария Петровна"));

        assert_eq!(
            named.replace(&line, ""),
            attempt(1, "status", None, None, "pull/1", None)
        );
    }

    #[test]
    fn the_name_question_repeats_the_group_and_the_chosen_subjects() {
        let prompt = registration_prompt("B9122", &["Android", "Backend"]);

        assert!(prompt.contains("B9122"), "{prompt}");
        assert!(prompt.contains("Android"), "{prompt}");
        assert!(prompt.contains("Backend"), "{prompt}");
        assert!(!registration_prompt("B9122", &[]).contains(&chosen_subjects(&[])));
    }

    fn penalty(points: impl Display) -> String {
        format!("−{points}")
    }

    fn numbers(text: &str) -> Vec<u32> {
        text.split(|character: char| !character.is_ascii_digit())
            .filter(|number| !number.is_empty())
            .map(|number| number.parse().unwrap())
            .collect()
    }

    fn late_by_one_period(deducted_from: DeductedFrom) -> Option<LatePenalty> {
        LatePolicy::new(7, 4, 4, deducted_from)
            .unwrap()
            .late_penalty(1)
    }

    fn regular(grade: Grade) -> String {
        grade_line(SubmissionKind::Regular, Some(grade)).unwrap()
    }

    fn late(penalty_per_period: u16, periods: u32, deducted_from: DeductedFrom) -> LatePenalty {
        LatePolicy::new(7, penalty_per_period, 4, deducted_from)
            .unwrap()
            .late_penalty(periods)
            .unwrap()
    }

    fn left(duration: TimeDelta) -> String {
        deadline_left(t0() + duration, t0())
    }

    #[test]
    fn a_late_card_shows_the_maximum_left_after_a_penalty_to_the_work_score() {
        let line = late_submission_line(late(4, 1, DeductedFrom::WorkScore), 10);

        assert!(line.contains(&penalty(4)), "{line}");
        assert!(line.contains(&out_of(6, 10)), "{line}");
    }

    #[test]
    fn a_penalty_above_the_scale_leaves_a_maximum_of_zero() {
        let line = late_submission_line(late(6, 2, DeductedFrom::WorkScore), 10);

        assert!(line.contains(&penalty(12)), "{line}");
        assert!(line.contains(&out_of(0, 10)), "{line}");
    }

    #[test]
    fn a_late_card_with_a_penalty_to_the_course_total_does_not_cap_the_score() {
        let line = late_submission_line(late(4, 1, DeductedFrom::CourseTotal), 10);

        assert!(line.contains(&penalty(4)), "{line}");
        assert_eq!(numbers(&line), [4], "{line}");
        assert_ne!(
            line,
            late_submission_line(late(4, 1, DeductedFrom::WorkScore), 10)
        );
    }

    #[test]
    fn the_score_question_explains_where_a_late_penalty_goes() {
        let on_time = review_score_question(10, None);
        let to_work = review_score_question(10, Some(late(4, 1, DeductedFrom::WorkScore)));
        let to_total = review_score_question(10, Some(late(4, 1, DeductedFrom::CourseTotal)));

        assert!(!on_time.contains('−'), "{on_time}");
        for question in [&to_work, &to_total] {
            assert!(question.starts_with(&on_time), "{question}");
            assert!(question.contains(&penalty(4)), "{question}");
        }
        assert_ne!(to_work, to_total);
    }

    #[test]
    fn the_decision_message_previews_the_grade_only_for_a_scored_acceptance() {
        let grade = Grade::new(8, 10, Some(late(4, 1, DeductedFrom::CourseTotal)));

        let accepted =
            review_decision(ReviewDecision::Accept, SubmissionKind::Regular, Some(grade));

        assert!(accepted.ends_with(&regular(grade)), "{accepted}");
        assert!(
            !review_decision(ReviewDecision::Reject, SubmissionKind::Regular, None)
                .contains(&regular(grade))
        );
        assert_ne!(
            review_decision(ReviewDecision::Accept, SubmissionKind::Regular, None),
            review_decision(ReviewDecision::Reject, SubmissionKind::Regular, None)
        );
    }

    #[test]
    fn an_on_time_grade_names_only_the_work_score_and_the_scale() {
        let line = regular(Grade::new(8, 10, None));

        assert!(line.contains(&out_of(8, 10)), "{line}");
        assert_eq!(numbers(&line), [8, 10], "{line}");
        assert!(!line.contains('−'), "{line}");
    }

    #[test]
    fn a_penalty_to_the_work_score_shows_the_raw_score_the_penalty_and_the_rest() {
        let line = regular(Grade::new(
            8,
            10,
            late_by_one_period(DeductedFrom::WorkScore),
        ));

        assert_eq!(numbers(&line), [8, 4, 4, 10], "{line}");
        assert!(line.contains('−'), "{line}");
        assert!(line.contains(&out_of(4, 10)), "{line}");
    }

    #[test]
    fn a_penalty_above_the_raw_score_leaves_zero_without_a_false_equation() {
        let line = regular(Grade::new(4, 5, Some(late(5, 1, DeductedFrom::WorkScore))));

        assert!(line.contains(&out_of(0, 5)), "{line}");
        assert_eq!(numbers(&line), [4, 5, 0, 5], "{line}");
        for (left, right) in line.split('=').zip(line.split('=').skip(1)) {
            let [.., minuend, subtrahend] = numbers(left)[..] else {
                panic!("{line}");
            };
            assert_eq!(
                i64::from(minuend) - i64::from(subtrahend),
                i64::from(numbers(right)[0]),
                "{line}"
            );
        }
    }

    #[test]
    fn a_penalty_to_the_course_total_keeps_the_work_score_and_names_the_penalty() {
        let line = regular(Grade::new(
            8,
            10,
            late_by_one_period(DeductedFrom::CourseTotal),
        ));
        let to_work = regular(Grade::new(
            8,
            10,
            late_by_one_period(DeductedFrom::WorkScore),
        ));

        assert!(line.contains(&out_of(8, 10)), "{line}");
        assert!(line.contains(&penalty(4)), "{line}");
        assert_ne!(line, to_work);
    }

    #[test]
    fn a_credited_makeup_names_the_credit_out_of_the_scale_without_a_penalty() {
        let line = grade_line(SubmissionKind::Makeup, Some(Grade::new(6, 10, None))).unwrap();

        assert!(line.starts_with(MAKEUP_MARK), "{line}");
        assert!(line.contains(&out_of(6, 10)), "{line}");
        assert!(!line.contains('−'), "{line}");
    }

    #[test]
    fn makeup_terms_name_the_credit_out_of_the_scale() {
        let ten = Grading::scored(10).unwrap();
        let six = MakeupTerms::scored(6, ten).unwrap();

        let line = makeup_terms_line(Some(six), ten);

        assert!(line.contains(&out_of(6, 10)), "{line}");
    }

    #[test]
    fn a_makeup_without_a_grade_is_still_marked_and_a_regular_one_is_not() {
        assert_eq!(
            grade_line(SubmissionKind::Makeup, None).as_deref(),
            Some(MAKEUP_MARK)
        );
        assert_eq!(grade_line(SubmissionKind::Regular, None), None);
        assert!(!regular(Grade::new(6, 10, None)).contains(MAKEUP_MARK));
    }

    #[test]
    fn the_grades_card_shows_sums_and_penalties_only_when_some_go_to_the_total() {
        let with_penalties = grades_header("Student", 14, 4, 10, 20);
        let without_penalties = grades_header("Student", 14, 0, 14, 20);

        assert!(numbers(&with_penalties).contains(&14), "{with_penalties}");
        assert!(with_penalties.contains(&penalty(4)), "{with_penalties}");
        assert!(with_penalties.contains(&out_of(10, 20)), "{with_penalties}");
        assert!(
            without_penalties.contains(&out_of(14, 20)),
            "{without_penalties}"
        );
        assert!(!without_penalties.contains('−'), "{without_penalties}");
        assert!(without_penalties.lines().count() < with_penalties.lines().count());
    }

    #[test]
    fn a_grades_card_line_names_only_a_penalty_to_the_total() {
        let to_total = grade_entry("Ownership", "8", 10, 4, false);
        let to_work = grade_entry("Traits", "4", 10, 0, false);

        assert!(to_total.contains(&out_of(8, 10)), "{to_total}");
        assert!(to_total.contains(&penalty(4)), "{to_total}");
        assert!(to_work.contains(&out_of(4, 10)), "{to_work}");
        assert!(!to_work.contains('−'), "{to_work}");
    }

    #[test]
    fn a_roster_line_shows_progress_only_when_the_group_has_assignments() {
        let with_progress = roster_student(7, "Анна", 2, 5);
        let without_progress = roster_student(7, "Анна", 0, 0);

        assert!(with_progress.starts_with('7'), "{with_progress}");
        assert!(with_progress.contains("Анна"), "{with_progress}");
        assert!(with_progress.contains(&out_of(2, 5)), "{with_progress}");
        let rest = without_progress
            .replacen('7', "", 1)
            .replacen("Анна", "", 1);
        assert!(
            rest.chars().all(|character| !character.is_alphanumeric()),
            "{without_progress}"
        );
    }

    #[test]
    fn the_teacher_help_leads_to_the_roster_from_the_courses_button() {
        let help = teacher_help();
        let paragraph = help
            .split("\n\n")
            .find(|paragraph| paragraph.contains(BUTTON_ROSTER))
            .unwrap_or_else(|| panic!("{help}"));

        let courses = paragraph.find(BUTTON_COURSES);
        assert!(
            courses.is_some_and(|courses| courses < paragraph.find(BUTTON_ROSTER).unwrap()),
            "{paragraph}"
        );
    }

    #[test]
    fn the_teacher_help_leads_to_the_grade_sheet_and_calls_it_a_snapshot() {
        let help = teacher_help();
        let paragraph = help
            .split("\n\n")
            .find(|paragraph| paragraph.contains(BUTTON_GRADE_SHEET))
            .unwrap_or_else(|| panic!("{help}"));

        assert!(
            paragraph.contains(&format!(
                "{BUTTON_COURSES} → Предмет → {BUTTON_GRADE_SHEET}"
            )),
            "{paragraph}"
        );
        assert!(paragraph.contains("снимок"), "{paragraph}");
    }

    #[test]
    fn only_the_accept_all_prompt_explains_the_scores_it_gives() {
        assert!(bulk_review_prompt(ReviewDecision::Accept, 3).contains(BULK_ACCEPT_SCORES));
        assert!(!bulk_review_prompt(ReviewDecision::Reject, 3).contains(BULK_ACCEPT_SCORES));
    }

    #[test]
    fn the_time_left_is_named_in_days_and_hours_from_a_whole_day() {
        let two_days = TimeDelta::days(2) + TimeDelta::hours(5) + TimeDelta::minutes(30);

        assert_eq!(numbers(&left(two_days)), [2, 5]);
        assert_eq!(numbers(&left(TimeDelta::days(1))), [1, 0]);
    }

    #[test]
    fn the_time_left_is_named_in_whole_hours_below_a_day() {
        let almost_a_day = TimeDelta::days(1) - TimeDelta::nanoseconds(1);

        assert_eq!(numbers(&left(almost_a_day)), [23]);
        assert_eq!(numbers(&left(TimeDelta::hours(1))), [1]);
        assert_ne!(left(TimeDelta::hours(1)), left(TimeDelta::minutes(1)));
    }

    #[test]
    fn the_time_left_is_named_in_whole_minutes_below_an_hour() {
        let almost_an_hour = TimeDelta::hours(1) - TimeDelta::nanoseconds(1);

        assert_eq!(numbers(&left(almost_an_hour)), [59]);
        assert_ne!(left(TimeDelta::minutes(5)), left(TimeDelta::hours(5)));
    }

    #[test]
    fn less_than_a_minute_left_is_still_a_minute_left() {
        for rest in [
            TimeDelta::seconds(59),
            TimeDelta::seconds(1),
            TimeDelta::milliseconds(500),
            TimeDelta::nanoseconds(1),
        ] {
            assert_eq!(left(rest), left(TimeDelta::minutes(1)), "{rest}");
        }
        assert_ne!(left(TimeDelta::minutes(1)), DEADLINE_PASSED);
    }

    #[test]
    fn the_deadline_has_passed_from_its_very_moment() {
        for passed in [
            TimeDelta::zero(),
            -TimeDelta::nanoseconds(1),
            -TimeDelta::hours(1),
        ] {
            assert_eq!(left(passed), DEADLINE_PASSED, "{passed}");
        }
    }

    #[test]
    fn a_file_size_is_shown_in_the_largest_unit_it_reaches() {
        for (size, shown) in [
            (0, "0 Б"),
            (1023, "1023 Б"),
            (1024, "1.0 КиБ"),
            (1_048_524, "1023.9 КиБ"),
            (1_048_576, "1.0 МиБ"),
            (5_242_880, "5.0 МиБ"),
        ] {
            assert_eq!(format_file_size(size), shown, "{size}");
        }
    }

    #[test]
    fn a_size_that_rounds_to_a_whole_mebibyte_is_shown_in_mebibytes() {
        for size in [1_048_525, 1_048_575] {
            assert_eq!(
                format_file_size(size),
                format_file_size(1_048_576),
                "{size}"
            );
        }
    }

    #[test]
    fn the_review_hub_names_makeups_only_when_they_wait() {
        assert!(review_hub(17, 3).contains('3'));
        assert!(!review_hub(17, 0).contains('🩹'));
        assert!(review_hub(17, 0).contains("17"));
    }

    #[test]
    fn a_finished_subject_names_the_rest_of_the_queue_only_when_work_is_left() {
        let done = subject_done("Backend", Some(5));
        assert!(done.contains("Backend") && done.contains('5'), "{done}");
        assert_eq!(
            subject_done("Backend", Some(0)),
            subject_done("Backend", None)
        );
    }

    #[test]
    fn an_empty_stream_is_reported_as_done() {
        assert_eq!(queue_left(Some(0)), REVIEW_QUEUE_DONE);
        assert!(queue_left(Some(16)).contains("16"));
        assert!(subject_left("Backend", Some(11)).contains("11"));
    }

    #[test]
    fn only_the_last_allowed_attempt_is_marked() {
        assert!(regular_attempt(2, 2).ends_with(LAST_ATTEMPT_MARK));
        assert!(!regular_attempt(2, 3).contains(LAST_ATTEMPT_MARK));
    }

    #[test]
    fn a_returned_attempt_names_what_is_left_of_what_is_allowed() {
        let line = attempt_returned(1, 3);
        assert!(line.contains(&out_of(1, 3)), "{line}");
    }

    #[test]
    fn a_list_entry_names_the_student_the_work_and_the_subject() {
        let entry = review_list_entry("Иванов", "ДЗ1", "Backend", "10.11 14:02");
        for fact in ["Иванов", "ДЗ1", "Backend", "10.11 14:02"] {
            assert!(entry.contains(fact), "{entry}");
        }
    }
}
