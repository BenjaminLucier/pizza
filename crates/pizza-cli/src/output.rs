//! Printing results as tables for people or JSON for scripts.

use anyhow::Result;
use pizza::{Menu, PricedOrder, ServiceMethod, StoreSearch, Tracking};
use serde_json::json;

use crate::Ctx;

pub(crate) fn stores(ctx: &Ctx, search: &StoreSearch, method: ServiceMethod) -> Result<()> {
    if ctx.json {
        println!("{}", serde_json::to_string_pretty(search)?);
        return Ok(());
    }
    println!(
        "Stores near {} ({}):",
        search.address,
        method.as_str().to_lowercase()
    );
    if search.stores.is_empty() {
        println!("  none found");
        return Ok(());
    }
    for store in &search.stores {
        let status = if store.accepts(method) {
            "open"
        } else {
            "closed"
        };
        let wait = store
            .wait(method)
            .map(|w| w.to_string())
            .unwrap_or_default();
        println!(
            "  {:<6} {:<7} {:>12}  {:>4.1} mi  {}",
            store.id,
            status,
            wait,
            store.min_distance,
            store.address_line()
        );
    }
    println!("\nOrder from one with: pizza order --store <ID> --item <CODE>");
    Ok(())
}

pub(crate) fn menu(ctx: &Ctx, menu: &Menu, query: &str) -> Result<()> {
    let found = menu.search(query);
    if ctx.json {
        println!("{}", serde_json::to_string_pretty(&found)?);
        return Ok(());
    }
    if found.is_empty() {
        println!("Nothing on the menu matches {query:?}.");
        return Ok(());
    }
    for variant in found {
        println!(
            "  {:<12} {:>7}  {}",
            variant.code,
            variant.price.to_string(),
            variant.name
        );
    }
    Ok(())
}

pub(crate) fn coupons(ctx: &Ctx, menu: &Menu, query: &str) -> Result<()> {
    let found = menu.search_coupons(query);
    if ctx.json {
        println!("{}", serde_json::to_string_pretty(&found)?);
        return Ok(());
    }
    for coupon in found {
        let price = if coupon.price.cents() == 0 {
            String::new()
        } else {
            coupon.price.to_string()
        };
        println!("  {:<8} {:>7}  {}", coupon.code, price, coupon.name);
    }
    Ok(())
}

pub(crate) fn toppings(ctx: &Ctx, menu: &Menu, code: &str) -> Result<()> {
    let variant = menu
        .variant(code)
        .ok_or_else(|| anyhow::anyhow!("{code} isn't on this store's menu"))?;
    let toppings = menu.toppings_for(variant).cloned().unwrap_or_default();
    if ctx.json {
        println!("{}", serde_json::to_string_pretty(&toppings)?);
        return Ok(());
    }
    println!("Toppings for {} ({}):", variant.code, variant.name);
    for topping in toppings.values() {
        println!("  {:<4} {}", topping.code, topping.name);
    }
    println!(
        "\nAdd them like: --item '{},P,M=extra,O@left'",
        variant.code
    );
    Ok(())
}

pub(crate) fn receipt(ctx: &Ctx, priced: &PricedOrder, currency: &str) -> Result<()> {
    let a = &priced.amounts;
    if ctx.json {
        let lines: Vec<_> = priced
            .lines
            .iter()
            .map(|l| {
                json!({ "code": l.code, "name": l.name, "quantity": l.quantity,
                              "amount": l.amount.to_string() })
            })
            .collect();
        let value = json!({
            "lines": lines,
            "menu": a.menu.to_string(),
            "discount": a.discount.to_string(),
            "delivery_fee": a.delivery_fee.to_string(),
            "surcharge": a.surcharge.to_string(),
            "tax": a.tax.to_string(),
            "total": a.customer.to_string(),
            "currency": currency,
            "estimated_wait_minutes": priced.estimated_wait_minutes,
            "warnings": priced.warnings,
        });
        println!("{}", serde_json::to_string_pretty(&value)?);
        return Ok(());
    }
    for line in &priced.lines {
        println!(
            "  {:>2} × {:<40} {:>8}",
            line.quantity,
            line.name,
            line.amount.to_string()
        );
    }
    let row = |label: &str, value: pizza::Money| {
        if value.cents() != 0 {
            println!("  {label:>45} {:>8}", value.to_string());
        }
    };
    row(
        "Discount",
        pizza::Money::from_cents(-a.discount.cents().abs()),
    );
    row("Delivery fee", a.delivery_fee);
    row("Surcharge", a.surcharge);
    row("Tax", a.tax);
    println!(
        "  {:>45} {:>8}",
        format!("Total ({currency})"),
        a.customer.to_string()
    );
    if !priced.estimated_wait_minutes.is_empty() {
        println!(
            "  Ready in about {} minutes.",
            priced.estimated_wait_minutes
        );
    }
    for warning in &priced.warnings {
        println!("  Note from Domino's: {warning}");
    }
    Ok(())
}

pub(crate) fn tracking(ctx: &Ctx, orders: &[Tracking]) -> Result<()> {
    if ctx.json {
        println!("{}", serde_json::to_string_pretty(orders)?);
        return Ok(());
    }
    for order in orders {
        let status = order.order_status.as_deref().unwrap_or("unknown");
        let bar = order.step().map_or_else(String::new, |step| {
            let filled = usize::from(step);
            format!("[{}{}] ", "🍕".repeat(filled), "·".repeat(5 - filled))
        });
        println!("{bar}{status}");
        if let Some(description) = &order.order_description {
            println!("  {description}");
        }
        if let Some(driver) = &order.driver_name {
            println!("  Driver: {driver}");
        }
        if let Some(wait) = &order.estimated_wait_minutes {
            println!("  Estimated: {wait} minutes");
        }
    }
    Ok(())
}
