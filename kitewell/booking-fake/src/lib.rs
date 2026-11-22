//! The booking kit's fake, for appos dev: kitewell:booking
//! (../wit/booking.wit) with the platform's own catalog, offers and quote
//! (../src/catalog.rs) and its slots' pages (../src/slots.rs), so an app
//! shows the real prices before it is deployed. Drafts it keeps in its own
//! directory, "/" in its WASI, one JSON file each.
//!
//! The review page, the platform's own at /book/<draft>, has a stand-in
//! here, the fake's page at /kitewell-booking/<draft>: the quote, and a
//! button that books the draft for a made-up customer, so the setup page
//! has a workspace to fill.

wit_bindgen::generate!({
    inline: "package kitewell:booking-fake;
             world fake {
                 import appos:framework/registry@0.1.0;
                 import appos:framework/page@0.1.0;
                 export appos:framework/handler@0.1.0;
                 export kitewell:booking/flow@0.1.0;
                 export kitewell:booking/choose@0.1.0;
                 export kitewell:booking/configure@0.1.0;
                 export kitewell:booking/terms@0.1.0;
                 export kitewell:booking/setup@0.1.0;
             }",
    path: ["../wit", "../../wit/appos.wit"],
    additional_derives: [serde::Serialize, serde::Deserialize],
    generate_all,
});

#[allow(dead_code)]
#[path = "../../src/catalog.rs"]
mod catalog;
#[path = "../../src/slots.rs"]
mod slots;

/// The kit's types, by the names catalog.rs and slots.rs use.
mod types {
    pub use crate::exports::kitewell::booking::flow::{
        AddOnInfo, Billing, CatalogInfo as Catalog, Line, PaymentTerms, Plan, PlanInfo, Quote,
        Slot, TemplateInfo,
    };

    // wit-bindgen makes the record; only this file can give it a Default.
    #[allow(clippy::derivable_impls)]
    impl Default for Quote {
        fn default() -> Quote {
            Quote {
                lines: vec![],
                billed_users: 0,
                per_year_cents: 0,
                contract_cents: 0,
                per_invoice_cents: 0,
                problems: vec![],
            }
        }
    }
}

use appos::framework::types::Request;
use appos::framework::{page, registry};
use catalog::{Offer, State};
use exports::kitewell::booking::flow::{
    Billing, Booking, CatalogInfo, Draft, Member, PaymentTerms, Plan, Slot,
};
use exports::kitewell::booking::{choose, configure, flow, setup, terms};
use serde::{Deserialize, Serialize};

/// Where workspaces and invites live, as on the platform.
const APP: &str = "https://app.kitewell.example";
/// The fake's own pages: its kit id's.
const PAGES: &str = "/kitewell-booking";
/// Who books a draft in appos dev: company, name, email.
const CUSTOMER: (&str, &str, &str) = ("Example Ltd (fake)", "Alex Example", "alex@example.com");

struct Fake;

impl flow::Guest for Fake {
    fn catalog() -> CatalogInfo {
        catalog::catalog()
    }

    fn get(id: String) -> Option<Draft> {
        load(&id).map(|kept| view(&id, kept.state))
    }

    fn link(id: String, to: Slot) -> String {
        page(&id, to)
    }

    fn next(id: String, after: Slot) -> String {
        let next = match after {
            Slot::Choose => Slot::Configure,
            Slot::Configure => Slot::Terms,
            Slot::Terms => Slot::Review,
            Slot::Review | Slot::Setup => Slot::Setup,
        };
        page(&id, next)
    }

    fn booked(id: String) -> Option<Booking> {
        booked(&id)
    }
}

impl choose::Guest for Fake {
    fn start() -> Draft {
        let (id, kept) = (random_id(), Kept::default());
        save(&id, &kept);
        view(&id, kept.state)
    }

    fn with_plan(id: String, plan: Plan, users: u32, package: String) -> Result<Draft, String> {
        change(&id, |s| {
            catalog::check_plan(plan, users)?;
            let package = package.trim();
            s.package = if package.is_empty() {
                plan_name(plan)
            } else {
                package.to_string()
            };
            (s.plan, s.users) = (Some(plan), users);
            // The offer's terms go with it.
            if s.offer.take().is_some() {
                let d = State::default();
                (s.billing, s.years, s.payment_terms) = (d.billing, d.years, d.payment_terms);
            }
            Ok(())
        })
    }

    fn with_offer(id: String, code: String) -> Result<Draft, String> {
        let offer =
            find_offer(&code).ok_or_else(|| format!("There is no offer {}", code.trim()))?;
        if let Some(why) = offer.expired(&today()) {
            return Err(why);
        }
        change(&id, |s| {
            s.package = offer.package.clone();
            (s.plan, s.users) = (Some(offer.plan), offer.users);
            (s.billing, s.years, s.payment_terms) =
                (offer.billing, offer.years, offer.payment_terms);
            s.offer = Some(offer.code.clone());
            Ok(())
        })
    }
}

impl configure::Guest for Fake {
    fn with_add_on(id: String, add_on: String, on: bool) -> Result<Draft, String> {
        change(&id, |s| {
            if !catalog::catalog().add_ons.iter().any(|a| a.id == add_on) {
                return Err(format!("There is no add-on {add_on}"));
            }
            s.add_ons.retain(|a| *a != add_on);
            if on {
                s.add_ons.push(add_on.clone());
            }
            Ok(())
        })
    }

    fn with_template(id: String, template: Option<String>) -> Result<Draft, String> {
        change(&id, |s| {
            if let Some(t) = &template
                && catalog::template_name(t).is_none()
            {
                return Err(format!("There is no template {t}"));
            }
            s.template = template;
            Ok(())
        })
    }
}

impl terms::Guest for Fake {
    fn with_terms(
        id: String,
        billing: Billing,
        years: u8,
        payment_terms: PaymentTerms,
    ) -> Result<Draft, String> {
        let offer = load(&id)
            .and_then(|kept| kept.state.offer)
            .and_then(|code| find_offer(&code));
        change(&id, |s| {
            catalog::check_terms(offer.as_ref(), billing, years, payment_terms)?;
            (s.billing, s.years, s.payment_terms) = (billing, years, payment_terms);
            Ok(())
        })
    }
}

impl setup::Guest for Fake {
    fn add_member(booking: String, name: String, email: String) -> Result<Member, String> {
        let (name, email) = (name.trim(), email.trim());
        let Some(b) = booked(&booking) else {
            return Err("There is no such booking".into());
        };
        if let Some(m) = b
            .members
            .iter()
            .find(|m| m.email.eq_ignore_ascii_case(email))
        {
            return Ok(m.clone());
        }
        if name.is_empty() {
            return Err("Their name is missing".into());
        }
        if !looks_like_email(email) {
            return Err(format!("{email} doesn't look like an email address"));
        }
        if b.members.len() >= b.quote.billed_users as usize {
            return Err(format!("All {} seats are taken", b.quote.billed_users));
        }
        let member = Member {
            name: name.into(),
            email: email.into(),
            invite: format!("{APP}/join/{}", random_id()),
        };
        if let Some(mut kept) = load(&booking) {
            kept.members.push(member.clone());
            save(&booking, &kept);
        }
        Ok(member)
    }
}

/// A draft as the fake keeps it: what it says, whether it was booked, and the
/// members added since.
#[derive(Default, Serialize, Deserialize)]
struct Kept {
    state: State,
    booked: bool,
    members: Vec<Member>,
}

/// A draft's file; none for what isn't a draft's id (32 hex digits).
fn file(id: &str) -> Option<String> {
    (id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| format!("/draft-{id}.json"))
}

fn load(id: &str) -> Option<Kept> {
    serde_json::from_str(&std::fs::read_to_string(file(id)?).ok()?).ok()
}

fn save(id: &str, kept: &Kept) {
    let Some(file) = file(id) else { return };
    let saved = serde_json::to_string(kept)
        .map_err(std::io::Error::other)
        .and_then(|json| std::fs::write(file, json));
    if let Err(e) = saved {
        eprintln!("the fake could not keep draft {id}: {e}");
    }
}

/// The draft as apps see it, with today's quote.
fn view(id: &str, state: State) -> Draft {
    let offer = state.offer.as_deref().and_then(find_offer);
    let quote = catalog::quote(&state, offer.as_ref(), &today());
    Draft {
        id: id.into(),
        package: state.package,
        plan: state.plan,
        users: state.users,
        add_ons: state.add_ons,
        template: state.template,
        billing: state.billing,
        years: state.years,
        payment_terms: state.payment_terms,
        offer: state.offer,
        quote,
    }
}

/// Changes a draft if `change` allows it: the new draft, or the reason in
/// words.
fn change(
    id: &str,
    change: impl FnOnce(&mut State) -> Result<(), String>,
) -> Result<Draft, String> {
    let Some(mut kept) = load(id) else {
        return Err("This booking isn't open any more. Please start again.".into());
    };
    if kept.booked {
        return Err("This booking is done.".into());
    }
    change(&mut kept.state)?;
    save(id, &kept);
    Ok(view(id, kept.state))
}

/// The booking of a draft booked on the fake's review page, by
/// `CUSTOMER`, who comes first among its members.
fn booked(id: &str) -> Option<Booking> {
    let kept = load(id).filter(|kept| kept.booked)?;
    let draft = view(id, kept.state);
    let (company, name, email) = CUSTOMER;
    let mut members = vec![Member {
        name: name.into(),
        email: email.into(),
        invite: format!("{APP}/join/{id}"),
    }];
    members.extend(kept.members);
    Some(Booking {
        id: id.into(),
        company: company.into(),
        package: draft.package,
        users: draft.users,
        workspace: format!("{APP}/w/example-ltd-{}", &id[..6]),
        members,
        project: draft.template.as_deref().and_then(catalog::template_name),
        quote: draft.quote,
    })
}

/// Where a slot's page is for a draft: the app's, or the platform's own
/// for review.
fn page(id: &str, to: Slot) -> String {
    match slots::SLOTS.iter().find(|(slot, _)| *slot == to) {
        Some((_, path)) => format!("{path}?draft={id}"),
        None => format!("{PAGES}/{id}"),
    }
}

fn find_offer(code: &str) -> Option<Offer> {
    catalog::seed_offers()
        .into_iter()
        .find(|o| o.code.eq_ignore_ascii_case(code.trim()))
}

fn plan_name(plan: Plan) -> String {
    catalog::catalog()
        .plans
        .into_iter()
        .find(|p| p.plan == plan)
        .map_or_else(String::new, |p| p.name)
}

fn looks_like_email(email: &str) -> bool {
    email.split_once('@').is_some_and(|(user, domain)| {
        !user.is_empty() && domain.contains('.') && !email.contains(' ')
    })
}

/// 128 random bits, as 32 hex digits.
fn random_id() -> String {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).expect("WASI gives randomness");
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Today, like 2026-11-22.
fn today() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let days = i64::try_from(secs / 86_400).unwrap_or(0);
    chrono::NaiveDate::from_ymd_opt(1970, 1, 1)
        .and_then(|epoch| epoch.checked_add_signed(chrono::TimeDelta::days(days)))
        .map_or_else(String::new, |d| d.format("%Y-%m-%d").to_string())
}

/// The review page's stand-in: GET shows the draft's quote, POST books it
/// and sends the customer on to setup, as the platform's /book does.
impl exports::appos::framework::handler::Guest for Fake {
    fn init() {
        registry::add_route("GET", "/:draft", "review");
        registry::add_route("POST", "/:draft", "book");
    }

    fn start(handler: String, req: Request) {
        let id = req
            .params
            .iter()
            .find(|(name, _)| name == "draft")
            .map_or("", |(_, value)| value.as_str());
        let Some(mut kept) = load(id) else {
            page::set_status(404);
            page::set_html(
                "page",
                "<div class=\"fake\"><h1>There is no such draft</h1></div>",
            );
            return;
        };
        let draft = view(id, kept.state.clone());
        if handler == "book" && !kept.booked && draft.quote.problems.is_empty() {
            kept.booked = true;
            save(id, &kept);
            page::redirect(&page(id, Slot::Setup));
            return;
        }
        page::add_header("<title>Review (fake)</title>");
        page::add_header(&format!("<style>{STYLE}</style>"));
        page::set_html("page", &review(&req.base, &draft, kept.booked));
    }
}

/// The review page: what the draft costs, and Book.
fn review(base: &str, draft: &Draft, booked: bool) -> String {
    let q = &draft.quote;
    let lines: String = q
        .lines
        .iter()
        .map(|l| {
            format!(
                "<tr><td>{}</td><td>{}</td></tr>",
                escape(&l.label),
                money(l.cents)
            )
        })
        .collect();
    let problems: String = q
        .problems
        .iter()
        .map(|p| format!("<li>{}</li>", escape(p)))
        .collect();
    let action = if booked {
        format!(
            "<p>Booked. <a href=\"{}\">On to setup</a></p>",
            page(&draft.id, Slot::Setup)
        )
    } else if problems.is_empty() {
        format!(
            "<form method=\"post\" action=\"{base}/{id}\"><button>Book for {company}</button></form>",
            base = escape(base),
            id = escape(&draft.id),
            company = escape(CUSTOMER.0),
        )
    } else {
        format!("<ul class=\"problems\">{problems}</ul>")
    };
    format!(
        "<div class=\"fake\">\
         <p class=\"note\">appos dev: the booking kit's fake stands in for the platform's review page.</p>\
         <h1>Review: {package}</h1>\
         <table>{lines}\
         <tr class=\"sum\"><td>Per year</td><td>{year}</td></tr>\
         <tr><td>Per invoice</td><td>{invoice}</td></tr>\
         <tr><td>For the contract, {years} year(s)</td><td>{contract}</td></tr></table>\
         {action}</div>",
        package = escape(&draft.package),
        year = money(i64::try_from(q.per_year_cents).unwrap_or(i64::MAX)),
        invoice = money(i64::try_from(q.per_invoice_cents).unwrap_or(i64::MAX)),
        contract = money(i64::try_from(q.contract_cents).unwrap_or(i64::MAX)),
        years = draft.years,
    )
}

/// 2_900_050 as "$29,000.50", 2_900_000 as "$29,000".
fn money(cents: i64) -> String {
    let (sign, cents) = if cents < 0 {
        ("-", -cents)
    } else {
        ("", cents)
    };
    let digits = (cents / 100).to_string();
    let mut dollars = String::new();
    for (i, d) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            dollars.push(',');
        }
        dollars.push(d);
    }
    match cents % 100 {
        0 => format!("{sign}${dollars}"),
        c => format!("{sign}${dollars}.{c:02}"),
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

const STYLE: &str = "
.fake { max-width: 40rem; margin: 0 auto; padding: 3rem 1.25rem;
  font: 17px/1.55 ui-sans-serif, system-ui, sans-serif; color: #0f1222; }
.fake h1 { font-size: 2rem; margin: 0 0 1.5rem; }
.fake .note { color: #6b7085; font-size: .9rem; }
.fake table { width: 100%; border-collapse: collapse; margin: 0 0 2rem; }
.fake td { padding: .45rem 0; border-bottom: 1px solid #e3e5ee; }
.fake td + td { text-align: right; font-variant-numeric: tabular-nums; }
.fake .sum td { font-weight: 700; }
.fake button { font: 600 1rem ui-sans-serif, system-ui, sans-serif; padding: .7rem 1.3rem;
  background: #ffd23f; border: 2px solid #0f1222; border-radius: 6px; cursor: pointer; }
.fake .problems { color: #b42318; }
";

export!(Fake);
