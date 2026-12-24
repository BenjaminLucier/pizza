//! Putting an order together at the terminal: `pizza order` without `--item`.
//!
//! Each question is an inquire prompt in the theme's colours, on stderr. The cart is re-priced
//! after every change, so the receipt on screen is what the store would charge. Esc goes back a
//! step; Ctrl-C leaves without ordering.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::LazyLock;

use anyhow::{Result, bail};
use fuzzy_matcher::FuzzyMatcher;
use fuzzy_matcher::skim::SkimMatcherV2;
use inquire::list_option::ListOption;
use inquire::validator::Validation;
use inquire::{Confirm, CustomType, InquireError, MultiSelect, Select, Text};

use super::cart::{self, Cart};
use crate::chain::{Chain, Quote};
use crate::model::{Amount, Coupon, Item, Menu, MenuItem, Order, Portion, Topping};
use crate::output;
use crate::theme::{self, MUTED, paint};

/// What to do next with the cart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Action {
    Add,
    Change,
    Remove,
    Coupons,
    Notes,
    CheckOut,
    Quit,
}

impl fmt::Display for Action {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Add => "Add an item",
            Self::Change => "Change an item",
            Self::Remove => "Remove an item",
            Self::Coupons => "Coupons",
            Self::Notes => "Notes for the driver",
            Self::CheckOut => "Check out",
            Self::Quit => "Leave without ordering",
        })
    }
}

/// Builds the order in a cart. Returns the cart and its price once the user checks out, or
/// `None` if they leave without ordering.
pub(crate) async fn build<C: Chain>(
    chain: &C,
    menu: &Menu,
    base: &Order,
) -> Result<Option<(Cart, C::Quote)>> {
    output::note(&paint(
        MUTED,
        "Build your order. Type to filter a list, ↑↓ to move, Enter to choose, Esc to go back.",
    ))?;
    // Coupons and notes given as flags start out in the cart.
    let mut cart = Cart {
        items: Vec::new(),
        coupons: base.coupons.clone(),
        notes: base.instructions.clone(),
    };
    match item(menu, None)? {
        Some(first) => cart.items.push(first),
        None => return Ok(None),
    }
    // The cart as last priced, and its price, so going back without a change doesn't ask again.
    let mut priced: Option<(Cart, Option<C::Quote>)> = None;
    loop {
        if priced.as_ref().is_none_or(|(was, _)| *was != cart) {
            priced = Some((cart.clone(), price(chain, &cart, base).await?));
        }
        let ready = priced.as_ref().is_some_and(|(_, quote)| quote.is_some());
        match action(&cart, ready)? {
            Action::Add => {
                if let Some(added) = item(menu, None)? {
                    cart.items.push(added);
                }
            }
            Action::Change => {
                if let Some(index) = line(menu, &cart, "Change which item?")?
                    && let Some(changed) = item(menu, Some(&cart.items[index]))?
                {
                    cart.items[index] = changed;
                }
            }
            Action::Remove => {
                if let Some(index) = line(menu, &cart, "Remove which item?")? {
                    cart.items.remove(index);
                }
            }
            Action::Coupons => {
                if let Some(chosen) = coupons(menu, base, &cart.coupons)? {
                    cart.coupons = chosen;
                }
            }
            Action::Notes => {
                let prompt = Text::new("Notes for the driver:")
                    .with_initial_value(&cart.notes)
                    .with_help_message("such as a gate code; leave empty for none")
                    .with_render_config(theme::prompt());
                if let Some(notes) = answer(prompt.prompt())? {
                    notes.trim().clone_into(&mut cart.notes);
                }
            }
            Action::CheckOut => {
                if let Some((_, Some(quote))) = priced.take() {
                    return Ok(Some((cart, quote)));
                }
            }
            Action::Quit => return Ok(None),
        }
    }
}

/// Prices the cart and shows the receipt, or says why it couldn't be priced.
async fn price<C: Chain>(chain: &C, cart: &Cart, base: &Order) -> Result<Option<C::Quote>> {
    if cart.items.is_empty() {
        output::note(&paint(MUTED, "\nThe cart is empty."))?;
        return Ok(None);
    }
    let order = cart.order(base);
    match output::waiting("Pricing the cart", chain.price(&order)).await {
        Ok(quote) => {
            output::cart(quote.receipt())?;
            Ok(Some(quote))
        }
        Err(error) => {
            let error = anyhow::Error::from(error);
            output::warning(&format!("the store can't price this cart: {error:#}"))?;
            Ok(None)
        }
    }
}

fn action(cart: &Cart, priced: bool) -> Result<Action> {
    let mut actions = vec![Action::Add];
    if !cart.items.is_empty() {
        actions.extend([Action::Change, Action::Remove]);
    }
    actions.extend([Action::Coupons, Action::Notes]);
    if priced {
        actions.push(Action::CheckOut);
    }
    actions.push(Action::Quit);
    let start = actions
        .iter()
        .position(|a| *a == Action::CheckOut)
        .unwrap_or(0);
    loop {
        let prompt = Select::new("What next?", actions.clone())
            .with_starting_cursor(start)
            .without_filtering()
            .with_help_message("↑↓ to move, Enter to choose")
            .with_render_config(theme::prompt());
        if let Some(action) = answer(prompt.prompt())? {
            return Ok(action);
        }
        // Esc here is the same as leaving, which a stray key shouldn't do to a full cart.
        if cart.items.is_empty() {
            return Ok(Action::Quit);
        }
        let leave = Confirm::new("Leave without ordering?")
            .with_default(false)
            .with_render_config(theme::prompt());
        if answer(leave.prompt())? == Some(true) {
            return Ok(Action::Quit);
        }
    }
}

/// A line of the cart, to change or remove.
fn line(menu: &Menu, cart: &Cart, question: &str) -> Result<Option<usize>> {
    let lines: Vec<Choice<usize>> = cart
        .items
        .iter()
        .enumerate()
        .map(|(index, item)| Choice(index, describe(menu, item)))
        .collect();
    let prompt = Select::new(question, lines)
        .without_filtering()
        .with_help_message("↑↓ to move, Enter to choose")
        .with_render_config(theme::prompt());
    Ok(answer(prompt.prompt())?.map(|choice| choice.0))
}

/// Asks for an item: which one (unless it's being changed), how many, and its toppings.
fn item(menu: &Menu, existing: Option<&Item>) -> Result<Option<Item>> {
    let menu_item = match existing {
        Some(item) => match menu.item(&item.code) {
            Some(found) => found,
            None => bail!("{} isn't on this store's menu any more", item.code),
        },
        None => match pick_item(menu)? {
            Some(found) => found,
            None => return Ok(None),
        },
    };
    let question = format!("How many {}?", menu_item.name);
    let quantity = CustomType::<u32>::new(&question)
        .with_default(existing.map_or(1, |item| item.quantity))
        .with_error_message("type a whole number")
        .with_validator(|n: &u32| {
            Ok(if *n == 0 {
                Validation::Invalid("at least 1".into())
            } else {
                Validation::Valid
            })
        })
        .with_render_config(theme::prompt());
    let Some(quantity) = answer(quantity.prompt())? else {
        return Ok(None);
    };
    let kept = existing
        .map(|item| item.toppings.clone())
        .unwrap_or_default();
    let Some(toppings) = toppings(menu, menu_item, &kept)? else {
        return Ok(None);
    };
    Ok(Some(Item {
        code: menu_item.code.clone(),
        quantity,
        toppings,
    }))
}

fn pick_item(menu: &Menu) -> Result<Option<&MenuItem>> {
    let mut items: Vec<&MenuItem> = menu.items.iter().collect();
    items.sort_by(|a, b| {
        a.price
            .cmp(&b.price)
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| a.code.cmp(&b.code))
    });
    let width = items.iter().map(|i| i.code.len()).max().unwrap_or(0);
    let choices: Vec<Choice<&MenuItem>> = items
        .into_iter()
        .map(|item| {
            let text = format!(
                "{:<width$}  {:>6}  {}",
                item.code,
                item.price.to_string(),
                item.name
            );
            Choice(item, text)
        })
        .collect();
    let prompt = Select::new("Add which item?", choices)
        .with_page_size(12)
        .with_scorer(&every_word)
        .with_help_message("type words to filter, like: large hand tossed")
        .with_render_config(theme::prompt());
    Ok(answer(prompt.prompt())?.map(|choice| choice.0))
}

/// The toppings for an item, starting from what it has: those it comes with are ticked, and
/// unticking one takes it off.
fn toppings(
    menu: &Menu,
    item: &MenuItem,
    kept: &BTreeMap<String, (Amount, Portion)>,
) -> Result<Option<BTreeMap<String, (Amount, Portion)>>> {
    let available = menu.toppings_for(item);
    if available.is_empty() {
        return Ok(Some(BTreeMap::new()));
    }
    let ticked_before = cart::ticked(item, kept);
    let choices: Vec<Choice<&Topping>> = available
        .iter()
        .map(|topping| {
            let comes_with = item.default_toppings.contains(&topping.code);
            let text = if comes_with {
                format!("{} {}", topping.name, paint(MUTED, "(comes with it)"))
            } else {
                topping.name.clone()
            };
            Choice(topping, text)
        })
        .collect();
    let defaults: Vec<usize> = choices
        .iter()
        .enumerate()
        .filter(|(_, c)| ticked_before.contains(&c.0.code))
        .map(|(index, _)| index)
        .collect();
    let comes_with = item.default_toppings.clone();
    let names: Vec<(String, String)> = available
        .iter()
        .map(|t| (t.code.clone(), t.name.clone()))
        .collect();
    let summary = move |ticked: &[ListOption<&Choice<&Topping>>]| {
        let codes: Vec<&str> = ticked.iter().map(|c| c.value.0.code.as_str()).collect();
        changes_summary(&codes, &comes_with, &names)
    };
    let prompt = MultiSelect::new("Toppings:", choices)
        .with_default(&defaults)
        .with_formatter(&summary)
        .with_page_size(12)
        .with_scorer(&every_word)
        .with_help_message("Space ticks or unticks, type to filter, Enter when done")
        .with_render_config(theme::prompt());
    let Some(ticked) = answer(prompt.prompt())? else {
        return Ok(None);
    };
    let ticked: Vec<String> = ticked.iter().map(|c| c.0.code.clone()).collect();
    let changes = cart::toppings(item, &ticked, kept);

    if ticked.is_empty() {
        return Ok(Some(changes));
    }
    adjust(available, item, &ticked, kept, changes).map(Some)
}

/// Asks which ticked toppings to change, then how much of each and where. Esc keeps what's been
/// chosen so far.
fn adjust(
    available: &[Topping],
    item: &MenuItem,
    ticked: &[String],
    kept: &BTreeMap<String, (Amount, Portion)>,
    mut changes: BTreeMap<String, (Amount, Portion)>,
) -> Result<BTreeMap<String, (Amount, Portion)>> {
    // Most orders leave amounts alone, so ask which toppings to change before asking how.
    let names: Vec<Choice<String>> = ticked
        .iter()
        .map(|code| {
            let name = available
                .iter()
                .find(|t| &t.code == code)
                .map_or(code.clone(), |t| t.name.clone());
            Choice(code.clone(), name)
        })
        .collect();
    let adjust = MultiSelect::new(
        "Make any topping light, extra or double, or put it on half?",
        names,
    )
    .with_page_size(12)
    .with_help_message("Enter to skip, or Space to pick toppings to change")
    .with_formatter(&|picked| {
        if picked.is_empty() {
            "no".to_owned()
        } else {
            let names: Vec<&str> = picked.iter().map(|c| c.value.1.as_str()).collect();
            names.join(", ")
        }
    })
    .with_render_config(theme::prompt());
    let Some(to_change) = answer(adjust.prompt())? else {
        return Ok(changes);
    };
    let to_change: Vec<String> = to_change.into_iter().map(|c| c.0).collect();
    let mut chosen = kept.clone();
    for code in &to_change {
        let name = available
            .iter()
            .find(|t| &t.code == code)
            .map_or(code.as_str(), |t| t.name.as_str());
        let (amount, portion) = changes
            .get(code)
            .copied()
            .unwrap_or((Amount::Normal, Portion::Whole));
        let amounts = [Amount::Light, Amount::Normal, Amount::Extra, Amount::Double];
        let start = amounts.iter().position(|a| *a == amount).unwrap_or(1);
        let question = format!("How much {name}?");
        let amount_prompt = Select::new(
            &question,
            amounts.iter().map(|a| Choice(*a, word(*a))).collect(),
        )
        .with_starting_cursor(start)
        .without_filtering()
        .with_help_message("↑↓ to move, Enter to choose")
        .with_render_config(theme::prompt());
        let Some(Choice(amount, _)) = answer(amount_prompt.prompt())? else {
            return Ok(changes);
        };
        let portions = [Portion::Whole, Portion::Left, Portion::Right];
        let start = portions.iter().position(|p| *p == portion).unwrap_or(0);
        let question = format!("{name} on which part?");
        let portion_prompt = Select::new(
            &question,
            portions
                .iter()
                .map(|p| Choice(*p, part(*p).to_owned()))
                .collect(),
        )
        .with_starting_cursor(start)
        .without_filtering()
        .with_help_message("↑↓ to move, Enter to choose")
        .with_render_config(theme::prompt());
        let Some(Choice(portion, _)) = answer(portion_prompt.prompt())? else {
            return Ok(changes);
        };
        chosen.insert(code.clone(), (amount, portion));
        changes = cart::toppings(item, ticked, &chosen);
    }
    Ok(changes)
}

/// A cart line in words: `2 × Large (14") Hand Tossed Pizza: + Pepperoni (extra), no Cheese`.
fn describe(menu: &Menu, item: &Item) -> String {
    let menu_item = menu.item(&item.code);
    let name = menu_item.map_or(item.code.as_str(), |i| i.name.as_str());
    let topping = |code: &str| {
        menu_item
            .map(|i| menu.toppings_for(i))
            .and_then(|list| list.iter().find(|t| t.code == code))
            .map_or(code.to_owned(), |t| t.name.clone())
    };
    let comes_with =
        |code: &str| menu_item.is_some_and(|i| i.default_toppings.iter().any(|d| d == code));
    let changes: Vec<String> = item
        .toppings
        .iter()
        .map(|(code, &(amount, portion))| {
            if amount == Amount::None {
                return format!("no {}", topping(code));
            }
            let sign = if comes_with(code) { "" } else { "+ " };
            let mut how = Vec::new();
            if amount != Amount::Normal {
                how.push(word(amount));
            }
            if portion != Portion::Whole {
                how.push(part(portion).trim_start_matches("the ").to_owned());
            }
            if how.is_empty() {
                format!("{sign}{}", topping(code))
            } else {
                format!("{sign}{} ({})", topping(code), how.join(", "))
            }
        })
        .collect();
    let mut text = format!("{} × {name}", item.quantity);
    if !changes.is_empty() {
        text.push_str(": ");
        text.push_str(&changes.join(", "));
    }
    text
}

/// The answer line for a topping list: what changes from how the item comes, such as
/// `+ Pepperoni, no Cheese`, or `as it comes`.
fn changes_summary(ticked: &[&str], comes_with: &[String], names: &[(String, String)]) -> String {
    let name = |code: &str| {
        names
            .iter()
            .find(|(c, _)| c == code)
            .map_or(code.to_owned(), |(_, n)| n.clone())
    };
    let added = ticked
        .iter()
        .filter(|code| !comes_with.iter().any(|d| d == *code))
        .map(|code| format!("+ {}", name(code)));
    let removed = comes_with
        .iter()
        .filter(|code| names.iter().any(|(c, _)| c == *code))
        .filter(|code| !ticked.contains(&code.as_str()))
        .map(|code| format!("no {}", name(code)));
    let changes: Vec<String> = added.chain(removed).collect();
    if changes.is_empty() {
        "as it comes".to_owned()
    } else {
        changes.join(", ")
    }
}

/// The coupons on the order: the store's coupons for how it's served, with the chosen ones
/// ticked. Coupons that can't go together are refused before the list closes.
fn coupons(menu: &Menu, base: &Order, chosen: &[String]) -> Result<Option<Vec<String>>> {
    let list = cart::coupons_for(menu, base.service_method, chosen);
    if list.is_empty() {
        output::note(&paint(MUTED, "This store has no coupons for this order."))?;
        return Ok(None);
    }
    let choices: Vec<Choice<Coupon>> = list
        .into_iter()
        .map(|coupon| {
            let price = coupon.price.map(|p| p.to_string()).unwrap_or_default();
            let text = format!(
                "{:<6} {:>6}  {}",
                coupon.code,
                price,
                shorten(&coupon.name, COUPON_NAME)
            );
            Choice(coupon, text)
        })
        .collect();
    let defaults: Vec<usize> = choices
        .iter()
        .enumerate()
        .filter(|(_, c)| {
            chosen
                .iter()
                .any(|code| code.eq_ignore_ascii_case(&c.0.code))
        })
        .map(|(index, _)| index)
        .collect();
    let prompt = MultiSelect::new("Coupons:", choices)
        .with_default(&defaults)
        .with_formatter(&|picked| {
            if picked.is_empty() {
                "none".to_owned()
            } else {
                let codes: Vec<&str> = picked.iter().map(|c| c.value.0.code.as_str()).collect();
                codes.join(", ")
            }
        })
        .with_page_size(12)
        .with_scorer(&every_word)
        .with_validator(|picked: &[ListOption<&Choice<Coupon>>]| {
            let coupons: Vec<&Coupon> = picked.iter().map(|c| &c.value.0).collect();
            Ok(match cart::conflict(&coupons) {
                Some(reason) => Validation::Invalid(reason.into()),
                None => Validation::Valid,
            })
        })
        .with_help_message(
            "Space ticks or unticks, Enter when done; the store says whether each one applies",
        )
        .with_render_config(theme::prompt());
    Ok(answer(prompt.prompt())?.map(|picked| picked.into_iter().map(|c| c.0.code).collect()))
}

/// The most of a coupon's name a list shows: Domino's names are often whole sentences.
const COUPON_NAME: usize = 64;

/// The text cut to `max` characters, ending in `…` when it was longer.
fn shorten(text: &str, max: usize) -> String {
    let text = text.trim();
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let cut: String = text.chars().take(max.saturating_sub(1)).collect();
    format!("{}…", cut.trim_end())
}

/// A list entry: the value, and the text shown for it (which the filter matches).
#[derive(Clone)]
struct Choice<T>(T, String);

impl<T> fmt::Display for Choice<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.1)
    }
}

/// How well an entry matches what's typed, best first. Entries with every word typed, in any
/// order, come first and in the list's order (`tossed large` finds `Large (14") Hand Tossed
/// Pizza`); below them, fuzzy matches catch typos and skipped letters (`lrg hnd`). Case doesn't
/// matter.
fn every_word<T>(input: &str, _: &T, text: &str, index: usize) -> Option<i64> {
    static MATCHER: LazyLock<SkimMatcherV2> =
        LazyLock::new(|| SkimMatcherV2::default().ignore_case());
    let text = anstream::adapter::strip_str(text).to_string();
    let fuzzy = MATCHER.fuzzy_match(&text, input);
    let lower = text.to_lowercase();
    let every = input
        .split_whitespace()
        .all(|word| lower.contains(&word.to_lowercase()));
    if every {
        // The closest first (`pepp` puts Pepperoni above Green Peppers), then the list's own
        // order: cheapest first, as `pizza menu` lists them.
        let index = i64::try_from(index).unwrap_or(BY_CLOSENESS - 1);
        Some(EVERY_WORD + fuzzy.unwrap_or(0) * BY_CLOSENESS - index)
    } else {
        fuzzy
    }
}

/// Lifts an entry with every word typed above any fuzzy match.
const EVERY_WORD: i64 = 1 << 40;

/// Ranks closeness above position in the list, for lists shorter than this.
const BY_CLOSENESS: i64 = 100_000;

fn word(amount: Amount) -> String {
    match amount {
        Amount::None => "none",
        Amount::Light => "light",
        Amount::Normal => "normal",
        Amount::Extra => "extra",
        Amount::Double => "double",
    }
    .to_owned()
}

const fn part(portion: Portion) -> &'static str {
    match portion {
        Portion::Whole => "the whole pizza",
        Portion::Left => "the left half",
        Portion::Right => "the right half",
    }
}

/// An answer, `None` when the user pressed Esc to go back. Ctrl-C ends the command.
fn answer<T>(result: std::result::Result<T, InquireError>) -> Result<Option<T>> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(InquireError::OperationCanceled) => Ok(None),
        Err(InquireError::OperationInterrupted) => bail!("not ordered"),
        Err(error) => Err(error.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::every_word;

    #[test]
    fn long_names_are_cut_with_an_ellipsis() {
        assert_eq!(super::shorten("Mix and match", 64), "Mix and match");
        assert_eq!(
            super::shorten("Two Medium Pizzas and more", 11),
            "Two Medium…"
        );
    }

    #[test]
    fn cart_lines_read_as_words() {
        use crate::model::{Item, Menu, MenuItem, Topping};
        let menu = Menu {
            items: vec![MenuItem {
                code: "14SCREEN".into(),
                name: "Large (14\") Hand Tossed Pizza".into(),
                topping_group: Some("Pizza".into()),
                default_toppings: vec!["X".into(), "C".into()],
                ..MenuItem::default()
            }],
            toppings: [(
                "Pizza".into(),
                [("C", "Cheese"), ("P", "Pepperoni"), ("X", "Sauce")]
                    .iter()
                    .map(|(code, name)| Topping {
                        code: (*code).into(),
                        name: (*name).into(),
                    })
                    .collect(),
            )]
            .into(),
            ..Menu::default()
        };
        let item: Item = "14SCREEN*2,C=double@left,P,X=none".parse().unwrap();
        assert_eq!(
            super::describe(&menu, &item),
            "2 × Large (14\") Hand Tossed Pizza: Cheese (double, left half), + Pepperoni, no Sauce"
        );
        let plain: Item = "14SCREEN".parse().unwrap();
        assert_eq!(
            super::describe(&menu, &plain),
            "1 × Large (14\") Hand Tossed Pizza"
        );
    }

    #[test]
    fn the_topping_answer_says_only_what_changes() {
        let names: Vec<(String, String)> = [("X", "Sauce"), ("C", "Cheese"), ("P", "Pepperoni")]
            .iter()
            .map(|(c, n)| ((*c).to_owned(), (*n).to_owned()))
            .collect();
        let comes_with = vec!["X".to_owned(), "C".to_owned()];
        assert_eq!(
            super::changes_summary(&["X", "C"], &comes_with, &names),
            "as it comes"
        );
        assert_eq!(
            super::changes_summary(&["X", "P"], &comes_with, &names),
            "+ Pepperoni, no Cheese"
        );
    }

    #[test]
    fn every_word_in_any_order_ranks_above_fuzzy_matches() {
        let text = "14SCREEN   15.99  Large (14\") Hand Tossed Pizza";
        let score = |input| every_word(input, &(), text, 0);
        let every = super::EVERY_WORD - 1000;
        assert!(score("tossed large").unwrap() > every);
        assert!(score("HAND 14screen").unwrap() > every);
        let typo = score("lrg hnd").expect("fuzzy matches skipped letters");
        assert!(typo < every);
        // Equally close every-word matches keep the list's order.
        assert!(every_word("large", &(), text, 0) > every_word("large", &(), text, 5));
        // A closer match beats an earlier one.
        let pepperoni = every_word("pepp", &(), "Pepperoni", 9);
        assert!(pepperoni > every_word("pepp", &(), "Green Peppers", 0));
        assert_eq!(score("thin"), None);
    }
}
