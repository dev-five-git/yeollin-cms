//! Screen and API for personal data that goes once a period is over. The plugins that have
//! the data erase it, and the framework keeps the periods and what was erased.

mod audit;
pub mod routes;

use yeollin_plugin::{
    yeollin_core::{carry_disposals, Previous},
    CarryOver, JobContext,
};

/// A restore must not take back what was erased, nor that it was.
async fn carry_over(context: JobContext, previous: Previous) -> anyhow::Result<()> {
    Ok(carry_disposals(&context.db, &previous).await?)
}

yeollin_plugin::yeollin_plugin! {
    name: "disposal",
    author: "DevFive",
    title: "Data disposal",
    title_ko: "개인정보 파기",
    description: "Chooses how long personal data stays, and shows what was erased.",
    description_ko: "개인정보의 보관 기간을 정하고, 파기 예정과 내역을 보여 줍니다.",
    personal_data: true,
    chooses_periods: true,
    carries_over: CarryOver::new(20, "the list of erased data", "파기 내역", carry_over)
        .after_erasing(),
}
