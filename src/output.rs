//! Printing results as tables for people or JSON for scripts.

use anyhow::Result;
use serde::Serialize;

use crate::Ctx;
use crate::model::{Country, Menu, Money, Placed, Receipt, ServiceMethod, StoreSearch, Tracking};

fn json(value: &impl Serialize) -> Result<()> {
    println!("{}", serde_json::to_string_pretty(value)?);
    Ok(())
}

pub(crate) fn stores(
    ctx: &Ctx,
    chain: &str,
    search: &StoreSearch,
    method: ServiceMethod,
    country: Country,
) -> Result<()> {
    if ctx.json {
        return json(search);
    }
    println!("{chain} stores near {} ({method}):", search.address);
    if search.stores.is_empty() {
        println!("  none found");
        return Ok(());
    }
    for store in &search.stores {
        let status = if store.open { "open" } else { "closed" };
        let wait = store.wait.map(|w| w.to_string()).unwrap_or_default();
        let distance = store
            .distance
            .map(|d| format!("{d:.1} {}", country.distance_unit()))
            .unwrap_or_default();
        println!(
            "  {:<6} {status:<7} {wait:>12}  {distance:>7}  {}",
            store.id, store.address
        );
    }
    println!("\nOrder from one with: pizza order --store <ID> --item <CODE>");
    Ok(())
}

pub(crate) fn menu(ctx: &Ctx, menu: &Menu, query: &str) -> Result<()> {
    let found = menu.search(query);
    if ctx.json {
        return json(&found);
    }
    if found.is_empty() {
        println!("Nothing on the menu matches {query:?}.");
    }
    for item in found {
        println!(
            "  {:<12} {:>7}  {}",
            item.code,
            item.price.to_string(),
            item.name
        );
    }
    Ok(())
}

pub(crate) fn coupons(ctx: &Ctx, menu: &Menu, query: &str) -> Result<()> {
    let found = menu.search_coupons(query);
    if ctx.json {
        return json(&found);
    }
    for coupon in found {
        let price = coupon.price.map(|p| p.to_string()).unwrap_or_default();
        println!("  {:<8} {price:>7}  {}", coupon.code, coupon.name);
    }
    Ok(())
}

pub(crate) fn toppings(ctx: &Ctx, menu: &Menu, code: &str) -> Result<()> {
    let item = menu
        .item(code)
        .ok_or_else(|| anyhow::anyhow!("{code} isn't on this store's menu"))?;
    let toppings = menu.toppings_for(item);
    if ctx.json {
        return json(&toppings);
    }
    if toppings.is_empty() {
        println!("Nothing goes on {} ({}).", item.code, item.name);
        return Ok(());
    }
    println!("Toppings for {} ({}):", item.code, item.name);
    for topping in toppings {
        println!("  {:<4} {}", topping.code, topping.name);
    }
    println!(
        "\nAdd them like: --item '{},{}=extra@left'",
        item.code, toppings[0].code
    );
    Ok(())
}

pub(crate) fn receipt(ctx: &Ctx, receipt: &Receipt) -> Result<()> {
    if ctx.json {
        return json(receipt);
    }
    for line in &receipt.lines {
        println!(
            "  {:>2} × {:<40} {:>8}",
            line.quantity,
            line.name,
            line.amount.to_string()
        );
    }
    let row = |label: &str, value: Money| {
        if value != Money::ZERO {
            println!("  {label:>45} {:>8}", value.to_string());
        }
    };
    row("Discount", Money::from_cents(-receipt.discount.cents()));
    row("Delivery fee", receipt.delivery_fee);
    row("Surcharge", receipt.surcharge);
    row("Tax", receipt.tax);
    println!(
        "  {:>45} {:>8}",
        format!("Total ({})", receipt.currency),
        receipt.total.to_string()
    );
    if let Some(wait) = &receipt.estimated_wait_minutes {
        println!("  Ready in about {wait} minutes.");
    }
    for note in &receipt.notes {
        println!("  Note from the store: {note}");
    }
    Ok(())
}

pub(crate) fn placed(ctx: &Ctx, placed: &Placed, phone: &str) -> Result<()> {
    if ctx.json {
        return json(placed);
    }
    println!("\n🍕 Ordered. Order {} is on its way.", placed.order_id);
    println!("   Total {} {}.", placed.total, placed.currency);
    if let Some(wait) = &placed.estimated_wait_minutes {
        println!("   About {wait} minutes.");
    }
    println!("   Follow it with: pizza track {phone}");
    Ok(())
}

pub(crate) fn tracking(ctx: &Ctx, orders: &[Tracking]) -> Result<()> {
    if ctx.json {
        return json(&orders);
    }
    for order in orders {
        let bar = order.stage.map_or_else(String::new, |stage| {
            let done = stage.step();
            format!("[{}{}] ", "🍕".repeat(done), "·".repeat(5 - done))
        });
        let status = if order.status.is_empty() {
            "unknown"
        } else {
            order.status.as_str()
        };
        println!("{bar}{status}");
        if let Some(description) = &order.description {
            println!("  {description}");
        }
        if let Some(driver) = &order.driver {
            println!("  Driver: {driver}");
        }
        if let Some(wait) = &order.estimated_wait_minutes {
            println!("  Estimated: {wait} minutes");
        }
    }
    Ok(())
}
