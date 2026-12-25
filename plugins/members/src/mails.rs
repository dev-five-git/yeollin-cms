//! What members get by mail. Only when they ask for another password.

use yeollin_plugin::{FirstWords, MailTemplate, MailValue, WidgetText};

pub(crate) const RESET: &str = "members-reset";
pub(crate) const NAME: &str = "name";
pub(crate) const LINK: &str = "reset-link";

pub(crate) fn reset() -> MailTemplate {
    MailTemplate::new(
        RESET,
        WidgetText::new("Password reset", "비밀번호 재설정"),
        WidgetText::new(
            "Goes to members who ask for another password. The link works once, for 30 minutes.",
            "회원이 비밀번호 재설정을 요청하면 그 회원에게 갑니다. 링크는 30분 동안 한 번만 쓸 수 있습니다.",
        ),
        FirstWords {
            subject: "[{{site-name}}] Choose a new password",
            body: "<p>Hello {{name}},</p><p>Choose a new password here. It works once, for 30 minutes: {{reset-link}}</p><p>If you did not ask for this, you can ignore this mail. Your password stays as it is.</p>",
        },
        FirstWords {
            subject: "[{{site-name}}] 비밀번호를 새로 정해 주세요",
            body: "<p>{{name}} 님, 안녕하세요.</p><p>아래 주소에서 새 비밀번호를 정해 주세요. 30분 동안 한 번만 쓸 수 있습니다. {{reset-link}}</p><p>요청하지 않으셨다면 이 메일은 무시하셔도 됩니다. 비밀번호는 바뀌지 않습니다.</p>",
        },
    )
    .with(MailValue::new(
        NAME,
        WidgetText::new("Name", "이름"),
        WidgetText::new("Sky Kim", "김하늘"),
    ))
    .with(
        MailValue::new(
            LINK,
            WidgetText::new("Reset link", "재설정 링크"),
            WidgetText::new("https://www.example.com/reset?token=…", "https://www.example.com/reset?token=…"),
        )
        .needed(),
    )
    .with(MailValue::site_name())
}

pub(crate) const SOCIAL: &str = "members-social-sign-in";
pub(crate) const SERVICES: &str = "services";

pub(crate) fn social() -> MailTemplate {
    MailTemplate::new(
        SOCIAL,
        WidgetText::new("How to sign in with another service", "간편 가입 로그인 안내"),
        WidgetText::new(
            "Goes to members who only sign in with another service and ask for another password.",
            "간편 가입만 쓰는 회원이 비밀번호 재설정을 요청하면 그 회원에게 갑니다.",
        ),
        FirstWords {
            subject: "[{{site-name}}] How to sign in",
            body: "<p>Hello {{name}},</p><p>You joined with your {{services}} account, so you have no password here. Please sign in with {{services}} on the sign-in page.</p><p>If you did not ask for this, you can ignore this mail.</p>",
        },
        FirstWords {
            subject: "[{{site-name}}] 로그인 방법을 알려 드립니다",
            body: "<p>{{name}} 님, 안녕하세요.</p><p>{{services}} 계정으로 가입하셔서 비밀번호가 없습니다. 로그인 화면에서 {{services}}로 로그인해 주세요.</p><p>요청하지 않으셨다면 이 메일은 무시하셔도 됩니다.</p>",
        },
    )
    .with(MailValue::new(
        NAME,
        WidgetText::new("Name", "이름"),
        WidgetText::new("Sky Kim", "김하늘"),
    ))
    .with(
        MailValue::new(
            SERVICES,
            WidgetText::new("Service", "가입 방식"),
            WidgetText::new("Kakao", "카카오"),
        )
        .needed(),
    )
    .with(MailValue::site_name())
}
