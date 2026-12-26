//! Members of a site.
//!
//! People join, sign in, and leave on the site itself, through the public API. This plugin
//! is where administrators look after them. Administrators are no members.

mod audit;
mod connections;
mod consent;
mod digest;
mod disposing;
mod erasing;
mod finding;
mod importing;
mod joining;
mod leaving;
mod mails;
pub mod models;
mod password;
pub mod routes;
mod rules;
mod services;
mod session;
mod settings;
mod social;
mod visits;
mod widgets;

use sea_orm::{DatabaseConnection, EntityTrait, PaginatorTrait, Set};
use yeollin_plugin::{yeollin_core::random_id, AccountPlace, CarryOver, PluginJob, RestoreNote};

pub(crate) const PLUGIN_NAME: &str = "members";

yeollin_plugin::yeollin_plugin! {
    name: "members",
    author: "DevFive",
    title: "Members",
    title_ko: "회원",
    description: "Lets people join your site, and sign in.",
    description_ko: "방문자가 사이트에 가입하고 로그인하게 합니다.",
    set_up: [
        yeollin_plugin::SetUpStep::required(
            "Choose how people join. A password needs the page of your site where people choose another one, and other services need their keys and the pages to come back to.",
            "가입 방법을 정합니다. 비밀번호로 가입하려면 사이트의 비밀번호 재설정 화면 주소가, 간편 가입은 업체의 키와 돌아갈 주소가 필요합니다.",
        )
        .at("/members/settings"),
        yeollin_plugin::SetUpStep::required(
            "Put the terms and the privacy policy in force. Nobody who joins is asked to agree to the terms before that.",
            "이용약관과 개인정보처리방침을 시행합니다. 그 전에는 가입할 때 약관 동의를 묻지 않습니다.",
        )
        .at("/policies"),
    ],
    settings: MemberSettings,
    settings_check: settings::check,
    public_api_routes: [
        "/public",
        "/public/join",
        "/public/sign-in",
        "/public/sign-out",
        "/public/me",
        "/public/consents",
        "/public/email",
        "/public/password",
        "/public/leave",
        "/public/forgot",
        "/public/reset",
        "/public/social/start",
        "/public/social/finish",
        "/public/social/disconnect",
    ],
    // The services send people here, not the site.
    open_routes: ["/oauth/kakao", "/oauth/naver", "/oauth/google", "/oauth/apple"],
    on_init: initialize,
    runtime_storage: true,
    personal_data: true,
    needs: ["mail", "policies"],
    mails: [mails::reset(), mails::social()],
    widgets: [widgets::sign_up_trend()],
    disposals: [disposing::kind()],
    knows_visitors: session::VISITORS,
    jobs: [
        PluginJob::new("erase members who left", erasing::PAUSE, erasing::run),
        PluginJob::new("forget files of new members", importing::PAUSE, importing::tidy),
        PluginJob::new("forget people who did not join", importing::PAUSE, visits::tidy),
    ],
    after_restore: erasing::end_again,
    carries_over: CarryOver::new(
        30,
        "withdrawn consent",
        "회원이 거둔 동의",
        consent::carry_over,
    )
    .until_checked(
        "Do not send advertising before you have checked who withdrew consent.",
        "옮기지 못한 동의를 확인하기 전에는 광고를 보내지 마세요.",
    )
    .if_gone(
        "Ask for consent again before you send advertising.",
        "광고를 보내기 전에 동의를 다시 받으세요.",
    )
    .unless_checked(
        "If you have not checked who withdrew consent, ask for consent again before you send advertising.",
        "거둔 동의를 확인하지 않았으면 광고를 보내기 전에 동의를 다시 받으세요.",
    )
    .of_another(
        "If not, members who withdrew consent may be back to having given it, so ask for consent again before you send advertising.",
        "그럴 수 없으면 회원이 거둔 동의도 '동의'로 돌아갈 수 있으니, 광고를 보내기 전에 동의를 다시 받으세요.",
    ),
    stays_erased: RestoreNote::new(10, "members who left or were erased", "탈퇴하거나 파기한 회원"),
    goes_back: RestoreNote::new(
        10,
        "Members are signed out too, and their passwords and restrictions are those of the backup. Restrict those again whom you restricted after it.",
        "회원도 모두 로그아웃되고, 회원의 비밀번호와 이용 제한도 백업할 때로 돌아갑니다. 백업한 뒤에 제한한 회원은 다시 제한하세요.",
    ),
    needs_key: RestoreNote::new(
        10,
        "Members who only signed up with another service cannot sign in. Enter the secret keys of the services again.",
        "간편 가입으로만 가입한 회원은 로그인할 수 없습니다. 간편 가입 비밀 키를 다시 넣으면 됩니다.",
    ),
    accounts: [
        AccountPlace::column(models::accounts::Column::RegisteredBy),
        AccountPlace::column(models::accounts::Column::LeftBy),
        AccountPlace::column(models::notes::Column::Author),
        AccountPlace::column(models::restrictions::Column::CreatedBy),
        AccountPlace::column(models::restrictions::Column::LiftedBy),
        AccountPlace::column(models::services::Column::SavedBy),
    ],
}

/// There is always a kind that new members are of.
async fn initialize(db: DatabaseConnection) -> anyhow::Result<()> {
    vespertide::vespertide_migration!(&db).await?;
    if models::kinds::Entity::find().count(&db).await? == 0 {
        models::kinds::Entity::insert(models::kinds::ActiveModel {
            id: Set(random_id()),
            slug: Set("general".to_string()),
            name: Set("일반".to_string()),
            place: Set(0),
            is_default: Set(true),
        })
        .exec_without_returning(&db)
        .await?;
    }
    Ok(())
}

pub use consent::{Answer, Asks};
pub use finding::{LoginKind, MemberConditions, MemberRow, MemberStatus};
pub use importing::ImportRow;
pub use settings::{MemberSettings, Usernames};
pub use social::Service;
