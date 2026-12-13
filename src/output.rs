//! What `pizza` prints. The result goes to stdout: a table or lines for people, JSON for scripts.
//! Everything else (spinners, headings, hints, notes, prompts, errors) goes to stderr, so piping a
//! command gives only its result.
//!
//! Every write returns `io::Result`: a closed pipe ends the command quietly in `main`.

use std::future::Future;
use std::io::{self, Write};
use std::sync::LazyLock;
use std::time::Duration;

use comfy_table::{
    Cell, CellAlignment, ColumnConstraint, ContentArrangement, Table, Width, presets,
};
use indicatif::{MultiProgress, ProgressBar, ProgressDrawTarget};
use serde::Serialize;

use crate::Ctx;
use crate::model::{
    Country, Coupon, Menu, MenuItem, Money, Placed, Receipt, ServiceMethod, Stage, StoreSearch,
    Topping, Tracking,
};
use crate::theme::{self, ACCENT, GOOD, HEADING, INFO, MUTED, WARN, paint};

/// Every spinner there is, on stderr, so lines printed meanwhile can move them out of the way.
/// indicatif draws nothing when stderr isn't a terminal.
static BARS: LazyLock<MultiProgress> =
    LazyLock::new(|| MultiProgress::with_draw_target(ProgressDrawTarget::stderr()));

/// Writes part of the result to stdout, with its styles only at a terminal.
fn result(text: &str) -> io::Result<()> {
    BARS.suspend(|| writeln!(anstream::stdout(), "{text}"))
}

/// Writes a heading, hint or note to stderr, with its styles only at a terminal.
pub(crate) fn note(text: &str) -> io::Result<()> {
    BARS.suspend(|| writeln!(anstream::stderr(), "{text}"))
}

/// Writes `warning: …` to stderr: a problem that doesn't stop anything.
pub(crate) fn warning(text: &str) -> io::Result<()> {
    note(&format!("{} {text}", paint(WARN, "warning:")))
}

/// The result as JSON, exactly as `serde_json` pretty-prints it, then a newline.
fn json(value: &impl Serialize) -> anyhow::Result<()> {
    let text = serde_json::to_string_pretty(value)?;
    writeln!(io::stdout().lock(), "{text}")?;
    Ok(())
}

/// Shows a spinner on stderr while `work` runs, at a terminal only.
pub(crate) async fn waiting<T>(message: &str, work: impl Future<Output = T>) -> T {
    let _spinner = Spinner::show(message);
    work.await
}

/// A spinner that's there until it's dropped.
struct Spinner(ProgressBar);

impl Spinner {
    fn show(message: &str) -> Self {
        let bar = ProgressBar::new_spinner()
            .with_style(theme::spinner())
            .with_message(format!("{message}…"));
        let bar = BARS.add(bar);
        bar.enable_steady_tick(Duration::from_millis(80));
        Self(bar)
    }
}

impl Drop for Spinner {
    fn drop(&mut self) {
        self.0.finish_and_clear();
        BARS.remove(&self.0);
    }
}

/// A borderless table whose header is in `HEADING` and whose `right` columns are right-aligned.
/// It fits the terminal's width, wrapping the widest column, and is never wrapped elsewhere.
fn table(header: &[&str], right: &[usize]) -> Table {
    let mut table = Table::new();
    table
        .load_style(presets::NOTHING)
        .set_content_arrangement(ContentArrangement::Dynamic);
    if header.is_empty() {
        return table;
    }
    table.set_header(header.iter().map(|title| paint(HEADING, title)));
    for (index, column) in table.column_iter_mut().enumerate() {
        column.set_padding((0, 2));
        if right.contains(&index) {
            column.set_cell_alignment(CellAlignment::Right);
        }
    }
    table
}

/// A store's status: the word, in a role, so it reads the same without colour.
fn status(open: bool) -> String {
    if open {
        paint(GOOD, "open")
    } else {
        paint(WARN, "closed")
    }
}

/// A command for the user to run, in `INFO`.
fn command(text: &str) -> String {
    paint(INFO, text)
}

// --- stores -------------------------------------------------------------------------------------

pub(crate) fn stores(
    ctx: &Ctx,
    chain: &str,
    search: &StoreSearch,
    method: ServiceMethod,
    country: Country,
) -> anyhow::Result<()> {
    if ctx.json {
        return json(search);
    }
    if search.stores.is_empty() {
        note(&format!(
            "No {chain} stores near {} for {method}.",
            search.address
        ))?;
        return Ok(());
    }
    note(&paint(
        HEADING,
        format!("{chain} stores near {} ({method})", search.address),
    ))?;
    result(&stores_table(search, country))?;
    note(&format!(
        "\nOrder from one with: {}",
        command("pizza order --store <ID> --item <CODE>")
    ))?;
    Ok(())
}

fn stores_table(search: &StoreSearch, country: Country) -> String {
    let mut table = table(&["Store", "Status", "Wait", "Distance", "Address"], &[2, 3]);
    for store in &search.stores {
        let wait = store.wait.map(|w| w.to_string()).unwrap_or_default();
        let distance = store
            .distance
            .map(|d| format!("{d:.1} {}", country.distance_unit()))
            .unwrap_or_default();
        table.add_row([
            paint(ACCENT, &store.id),
            status(store.open),
            wait,
            distance,
            store.address.clone(),
        ]);
    }
    table.trim_fmt()
}

// --- menu ---------------------------------------------------------------------------------------

pub(crate) fn menu(ctx: &Ctx, menu: &Menu, query: &str) -> anyhow::Result<()> {
    let found = menu.search(query);
    if ctx.json {
        return json(&found);
    }
    if found.is_empty() {
        note(&format!("Nothing on the menu matches {query:?}."))?;
        return Ok(());
    }
    result(&menu_table(&found))?;
    Ok(())
}

fn menu_table(items: &[&MenuItem]) -> String {
    let mut table = table(&["Code", "Price", "Name"], &[1]);
    for item in items {
        table.add_row([
            paint(ACCENT, &item.code),
            item.price.to_string(),
            item.name.clone(),
        ]);
    }
    table.trim_fmt()
}

pub(crate) fn coupons(ctx: &Ctx, menu: &Menu, query: &str) -> anyhow::Result<()> {
    let found = menu.search_coupons(query);
    if ctx.json {
        return json(&found);
    }
    if found.is_empty() {
        note(&format!("No coupons match {query:?}."))?;
        return Ok(());
    }
    result(&coupons_table(&found))?;
    Ok(())
}

fn coupons_table(coupons: &[&Coupon]) -> String {
    let mut table = table(&["Code", "Price", "Name"], &[1]);
    for coupon in coupons {
        let price = coupon.price.map(|p| p.to_string()).unwrap_or_default();
        table.add_row([paint(ACCENT, &coupon.code), price, coupon.name.clone()]);
    }
    table.trim_fmt()
}

pub(crate) fn toppings(ctx: &Ctx, menu: &Menu, code: &str) -> anyhow::Result<()> {
    let item = menu
        .item(code)
        .ok_or_else(|| anyhow::anyhow!("{code} isn't on this store's menu"))?;
    let toppings = menu.toppings_for(item);
    if ctx.json {
        return json(&toppings);
    }
    if toppings.is_empty() {
        note(&format!("Nothing goes on {} ({}).", item.code, item.name))?;
        return Ok(());
    }
    note(&paint(
        HEADING,
        format!("Toppings for {} ({})", item.code, item.name),
    ))?;
    result(&toppings_table(toppings))?;
    note(&format!(
        "\nAdd them like: {}",
        command(&format!(
            "--item '{},{}=extra@left'",
            item.code, toppings[0].code
        ))
    ))?;
    Ok(())
}

fn toppings_table(toppings: &[Topping]) -> String {
    let mut table = table(&["Code", "Name"], &[]);
    for topping in toppings {
        table.add_row([paint(ACCENT, &topping.code), topping.name.clone()]);
    }
    table.trim_fmt()
}

// --- orders -------------------------------------------------------------------------------------

/// The widest a receipt's item names and descriptions get before they wrap, padding included.
const RECEIPT_TEXT: u16 = 46;

pub(crate) fn receipt(ctx: &Ctx, receipt: &Receipt) -> anyhow::Result<()> {
    if ctx.json {
        return json(receipt);
    }
    result(&receipt_text(receipt))?;
    Ok(())
}

/// The cart's receipt while the order is being put together: on stderr, with the prompts, since
/// it isn't the command's result.
pub(crate) fn cart(receipt: &Receipt) -> io::Result<()> {
    note(&format!("\n{}\n", receipt_text(receipt)))
}

/// The receipt: a line per item, then the charges that aren't zero and the total, then the wait
/// and the store's notes.
fn receipt_text(receipt: &Receipt) -> String {
    let mut table = table(&[], &[]);
    for line in &receipt.lines {
        table.add_row([
            format!("{} ×", line.quantity),
            line.name.clone(),
            line.amount.to_string(),
        ]);
        // What the store will make, defaults included, so a topping taken off by mistake shows.
        if let Some(description) = &line.description {
            table.add_row([String::new(), paint(MUTED, description), String::new()]);
        }
    }
    // The labels under the items line up with the amounts, as on a paper receipt.
    let total_row = |label: String, value: String| {
        vec![
            Cell::new(""),
            Cell::new(label).set_alignment(CellAlignment::Right),
            Cell::new(value),
        ]
    };
    let charges = [
        ("Discount", Money::from_cents(-receipt.discount.cents())),
        ("Delivery fee", receipt.delivery_fee),
        ("Surcharge", receipt.surcharge),
        ("Tax", receipt.tax),
    ];
    for (label, value) in charges {
        if value != Money::ZERO {
            table.add_row(total_row(paint(MUTED, label), paint(MUTED, value)));
        }
    }
    table.add_row(total_row(
        paint(HEADING, format!("Total ({})", receipt.currency)),
        paint(HEADING, receipt.total),
    ));
    for (index, column) in table.column_iter_mut().enumerate() {
        column.set_padding((0, 2));
        if index == 1 {
            // Long names and descriptions wrap here rather than push the amounts away.
            column.set_constraint(ColumnConstraint::UpperBoundary(Width::Fixed(RECEIPT_TEXT)));
        } else {
            column.set_cell_alignment(CellAlignment::Right);
        }
    }

    let mut lines = vec![table.trim_fmt()];
    if let Some(wait) = &receipt.estimated_wait_minutes {
        lines.push(format!("Ready in about {wait} minutes."));
    }
    for coupon in &receipt.coupons {
        lines.push(if coupon.applied {
            format!("{} Coupon {} applied.", paint(GOOD, "✓"), coupon.code)
        } else {
            format!(
                "{} Coupon {} doesn't apply: the order doesn't have what it needs.",
                paint(WARN, "!"),
                coupon.code
            )
        });
    }
    for note in &receipt.notes {
        lines.push(format!("{} Note from the store: {note}", paint(WARN, "!")));
    }
    lines.join("\n")
}

pub(crate) fn placed(ctx: &Ctx, placed: &Placed, phone: &str) -> anyhow::Result<()> {
    if ctx.json {
        return json(placed);
    }
    result(&placed_text(placed))?;
    note(&format!(
        "Follow it with: {}",
        command(&format!("pizza track {phone}"))
    ))?;
    Ok(())
}

fn placed_text(placed: &Placed) -> String {
    let mut lines = vec![
        String::new(),
        format!(
            "{} Order {} is on its way.",
            paint(GOOD, "✓ Ordered."),
            paint(ACCENT, &placed.order_id)
        ),
        format!("  Total {} {}.", placed.total, placed.currency),
    ];
    if let Some(wait) = &placed.estimated_wait_minutes {
        lines.push(format!("  About {wait} minutes."));
    }
    lines.join("\n")
}

// --- tracking -----------------------------------------------------------------------------------

pub(crate) fn tracking(ctx: &Ctx, orders: &[Tracking]) -> anyhow::Result<()> {
    if ctx.json {
        return json(&orders);
    }
    if !orders.is_empty() {
        result(&tracking_text(orders))?;
    }
    Ok(())
}

fn tracking_text(orders: &[Tracking]) -> String {
    let mut lines = Vec::new();
    for order in orders {
        let bar = order.stage.map_or_else(String::new, |stage| {
            let done = stage.step();
            format!(
                "[{}{}] ",
                "🍕".repeat(done),
                paint(MUTED, "·".repeat(5 - done))
            )
        });
        let role = if order.stage == Some(Stage::Ready) {
            GOOD
        } else {
            ACCENT
        };
        let status = if order.status.is_empty() {
            paint(MUTED, "unknown")
        } else {
            paint(role, &order.status)
        };
        lines.push(format!("{bar}{status}"));
        if let Some(description) = &order.description {
            lines.push(format!("  {description}"));
        }
        if let Some(driver) = &order.driver {
            lines.push(format!("  {} {driver}", paint(MUTED, "Driver:")));
        }
        if let Some(wait) = &order.estimated_wait_minutes {
            lines.push(format!("  {} {wait} minutes", paint(MUTED, "Estimated:")));
        }
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests;
