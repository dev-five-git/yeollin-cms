//! Screen and API for personal data that goes once a period is over. The plugins that have
//! the data erase it, and the framework keeps the periods and what was erased.

mod audit;
pub mod routes;

yeollin_plugin::yeollin_plugin! {
    name: "disposal",
    author: "DevFive",
    title: "Data disposal",
    title_ko: "개인정보 파기",
    description: "Chooses how long personal data stays, and shows what was erased.",
    description_ko: "개인정보의 보관 기간을 정하고, 파기 예정과 내역을 보여 줍니다.",
    // Its screens come later.
    frontend: false,
    personal_data: true,
}
