use devtools_balance_guard::{release_decision, Infrai, ReleaseDecision};
use std::env;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let key = env::var("INFRAI_API_KEY")?;
    let release_id = env::args().nth(1).unwrap_or_else(|| "release-local".into());
    let recipient = env::args().nth(2)
        .or_else(|| env::var("INFRAI_EMAIL_TO").ok())
        .ok_or("provide a recipient as the second argument or INFRAI_EMAIL_TO")?;
    let client = Infrai::new(key);
    let reserve = 5.0;
    let balance = client.account_balance().await?;
    let decision = release_decision(balance.balance, reserve);

    if decision == ReleaseDecision::RechargeFirst {
        client.configure_autorecharge(2.0, 20.0).await?;
        println!("build {release_id}: balance {:.2}; recharge configured before release", balance.balance);
    } else {
        println!("build {release_id}: balance {:.2}; release may continue", balance.balance);
    }
    let notice = format!("Build {release_id} checked its balance and selected {decision:?}.");
    client.send_release_notice(&recipient, "Release diagnostic", &notice).await?;
    println!("developer notification queued");
    Ok(())
}
