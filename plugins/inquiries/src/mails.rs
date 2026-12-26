//! What this plugin tells by mail.

use yeollin_plugin::{AgainAt, FirstWords, MailTemplate, MailValue, WidgetText};

use crate::state::hear;

pub(crate) const REPLY: &str = "inquiries-reply";
pub(crate) const NAME: &str = "name";
pub(crate) const TITLE: &str = "inquiry-title";
pub(crate) const ANSWER: &str = "answer";

pub(crate) const RECEIVED: &str = "inquiries-received";
pub(crate) const RECEIVED_AT: &str = "received-at";
pub(crate) const LINK: &str = "inquiry-link";

/// To the addresses in the settings. It says neither who asks nor what, as nobody can tell
/// who has read a mail.
pub(crate) fn received() -> MailTemplate {
    MailTemplate::new(
        RECEIVED,
        WidgetText::new("New inquiry", "문의 접수 알림"),
        WidgetText::new(
            "Goes to the addresses in the settings of inquiries when there is a new one. As they belong to administrators, it is always in the default language.",
            "새 문의가 들어오면 문의 설정에서 정한 주소로 보냅니다. 받는 사람이 관리자라 늘 기본 언어로 나갑니다.",
        ),
        FirstWords {
            subject: "[{{site-name}}] There is a new inquiry",
            body: "<p>There is a new inquiry.</p><p>Received at: {{received-at}}</p><p>You can read it here: {{inquiry-link}}</p>",
        },
        FirstWords {
            subject: "[{{site-name}}] 새 문의가 들어왔습니다",
            body: "<p>새 문의가 들어왔습니다.</p><p>접수 시각: {{received-at}}</p><p>아래 주소에서 확인하세요. {{inquiry-link}}</p>",
        },
    )
    .in_default_language()
    .with(MailValue::site_name())
    .with(MailValue::new(
        RECEIVED_AT,
        WidgetText::new("Received at", "접수 시각"),
        WidgetText::new("2026-12-25 14:22", "2026-12-25 14:22"),
    ))
    .with(
        MailValue::new(
            LINK,
            WidgetText::new("Inquiry link", "문의 링크"),
            WidgetText::new("https://cms.example.com/inquiries", "https://cms.example.com/inquiries"),
        )
        .needed(),
    )
}

/// To whoever asked, without what they wrote: with a wrong address someone else reads it.
pub(crate) fn reply() -> MailTemplate {
    MailTemplate::new(
        REPLY,
        WidgetText::new("Answer to an inquiry", "문의 답변"),
        WidgetText::new(
            "Goes to whoever asked, once you send an answer to the inquiry.",
            "1:1 문의에 답변을 보내면 문의한 사람에게 갑니다.",
        ),
        FirstWords {
            subject: "[{{site-name}}] Our answer to {{inquiry-title}}",
            body: "<p>Hello {{name}},</p><p>{{answer}}</p><p>If you have more questions, please send us a new inquiry.</p>",
        },
        FirstWords {
            subject: "[{{site-name}}] {{inquiry-title}} 답변드립니다",
            body: "<p>{{name}} 님, 안녕하세요.</p><p>{{answer}}</p><p>더 궁금한 점이 있으면 다시 문의해 주세요.</p>",
        },
    )
    .with(MailValue::new(
        NAME,
        WidgetText::new("Name", "이름"),
        WidgetText::new("Sky Kim", "김하늘"),
    ))
    .with(MailValue::new(
        TITLE,
        WidgetText::new("Inquiry title", "문의 제목"),
        WidgetText::new("Group visits", "단체 관람 문의"),
    ))
    .with(
        MailValue::new(
            ANSWER,
            WidgetText::new("Answer", "답변 내용"),
            WidgetText::new(
                "Groups of 20 or more can book two weeks ahead.",
                "20명 이상은 2주 전까지 예약하실 수 있습니다.",
            ),
        )
        .needed(),
    )
    .with(MailValue::site_name())
    .heard_by(hear)
    .sent_again_at(AgainAt {
        page: "/inquiries?id=",
        replaced: WidgetText::new(
            "The answer was sent again from the inquiry",
            "문의에서 답변을 다시 보냈습니다",
        ),
        possible: WidgetText::new(
            "You can send it again from the inquiry",
            "문의에서 다시 보낼 수 있습니다",
        ),
    })
}
