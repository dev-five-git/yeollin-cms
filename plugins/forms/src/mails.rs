//! What this plugin tells by mail.

use yeollin_plugin::{FirstWords, MailTemplate, MailValue, WidgetText};

pub(crate) const RECEIVED: &str = "forms-received";
pub(crate) const FORM_NAME: &str = "form-name";
pub(crate) const NUMBER: &str = "response-number";
pub(crate) const RECEIVED_AT: &str = "received-at";
pub(crate) const LINK: &str = "response-link";

/// To the addresses that a form has for it. It says that there is a response, but not what
/// is in it, as nobody can tell who has read a mail.
pub(crate) fn received() -> MailTemplate {
    MailTemplate::new(
        RECEIVED,
        WidgetText::new("New form response", "폼 접수 알림"),
        WidgetText::new(
            "Goes to the addresses of a form when it gets a response. As they belong to administrators, it is always in the default language.",
            "폼에 새 응답이 들어오면 폼마다 정한 주소로 보냅니다. 받는 사람이 관리자라 늘 기본 언어로 나갑니다.",
        ),
        FirstWords {
            subject: "[{{site-name}}] New response to {{form-name}}",
            body: "<p>There is a new response to {{form-name}}.</p><p>Response number: {{response-number}} / Received at: {{received-at}}</p><p>You can read it here: {{response-link}}</p>",
        },
        FirstWords {
            subject: "[{{site-name}}] {{form-name}}에 새 응답이 들어왔습니다",
            body: "<p>{{form-name}}에 새 응답이 들어왔습니다.</p><p>응답 번호: {{response-number}} / 접수 시각: {{received-at}}</p><p>아래 주소에서 확인하세요. {{response-link}}</p>",
        },
    )
    .in_default_language()
    .with(MailValue::site_name())
    .with(MailValue::new(
        FORM_NAME,
        WidgetText::new("Form name", "폼 이름"),
        WidgetText::new("Group visits", "단체 관람 신청"),
    ))
    .with(MailValue::new(
        NUMBER,
        WidgetText::new("Response number", "응답 번호"),
        WidgetText::new("12", "12"),
    ))
    .with(MailValue::new(
        RECEIVED_AT,
        WidgetText::new("Received at", "접수 시각"),
        WidgetText::new("2026-12-25 14:22", "2026-12-25 14:22"),
    ))
    .with(
        MailValue::new(
            LINK,
            WidgetText::new("Response link", "응답 링크"),
            WidgetText::new("https://cms.example.com/forms/submissions", "https://cms.example.com/forms/submissions"),
        )
        .needed(),
    )
}
