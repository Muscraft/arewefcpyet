//! One template struct per page, and the view rows they show.
//!
//! Everything a template prints is formatted here,
//! so templates only arrange it.

use std::collections::{BTreeMap, BTreeSet};

use askama::Template;
use fcp_model::analysis::{Index, Outcome, Status, WaitingOn};
use fcp_model::{
    Concern, ConcernState, Dataset, Disposition, Fcp, Issue, IssueRef, IssueState, Login, Team,
    TeamsSource, TransitionKind,
};
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};

use crate::Page;
use crate::fmt::{date, date_time, days, esc, plural, short_issue, thousands, title_html};

const LONGEST_ROWS: usize = 10;
const RECENT_DECISIONS: usize = 10;
/// Fewer FCPs in a year than this make its share too noisy to chart.
const CHARTED_FROM: usize = 10;
/// Teams with fewer finished FCPs get no chart of their own.
const TREND_FROM: usize = 100;

pub(crate) struct Layout {
    /// Prefix that leads from this page back to the site root.
    pub root: &'static str,
    pub title: String,
    pub nav: &'static str,
    pub as_of: String,
    /// Build time, in Unix seconds.
    pub built: i64,
}

pub(crate) struct Chip {
    pub class: &'static str,
    pub text: String,
}

impl Chip {
    fn new(class: &'static str, text: impl Into<String>) -> Self {
        Self {
            class,
            text: text.into(),
        }
    }
}

pub(crate) struct FcpRow {
    pub href: String,
    pub issue: String,
    pub title: String,
    pub teams: String,
    /// Space-separated, for client-side filtering.
    pub team_labels: String,
    pub disposition: &'static str,
    pub status: Chip,
    /// Days since proposed.
    pub age: String,
    pub approved: usize,
    pub reviewers: usize,
    pub percent: usize,
    pub waiting: Vec<Chip>,
    /// When the comment period ends, or ended.
    pub ends: String,
    /// `ends` in Unix seconds, for sorting.
    pub ends_key: i64,
}

pub(crate) struct ConcernRow {
    pub name: String,
    pub by: String,
    pub by_href: String,
    pub by_left: bool,
    pub age: String,
    pub fcp: FcpRow,
    pub blocks: String,
    pub only_blocker: bool,
}

pub(crate) struct TeamRow {
    pub href: String,
    pub name: String,
    pub label: String,
    /// A count, or a dash when the roster is unknown.
    pub members: String,
    pub proposed: usize,
    pub in_fcp: usize,
    pub concerns: usize,
    pub decisions: usize,
}

pub(crate) struct PersonRow {
    pub href: String,
    pub name: String,
    pub login: String,
    pub teams: String,
    pub to_review: usize,
    pub concerns: usize,
    pub proposed: usize,
    /// Width of the to-review bar, relative to the busiest row.
    pub percent: usize,
}

pub(crate) struct DecisionRow {
    pub href: String,
    pub issue: String,
    pub title: String,
    pub disposition: &'static str,
    pub at: String,
    /// `at` in Unix seconds, for sorting.
    pub at_key: i64,
}

pub(crate) struct Segment {
    /// A `seg-*` class, so the color follows the theme.
    pub class: &'static str,
    pub percent: f64,
    pub count: usize,
    pub label: &'static str,
}

pub(crate) struct Link {
    pub href: String,
    pub text: String,
}

#[derive(Template)]
#[template(path = "index.html")]
pub(crate) struct Overview {
    pub layout: Layout,
    pub proposed: usize,
    pub median_wait: String,
    pub in_fcp: usize,
    pub ending_week: usize,
    pub followup: usize,
    pub concerns: usize,
    pub concern_fcps: usize,
    pub breakdown: Vec<Segment>,
    pub departed_fcps: usize,
    pub ending: Vec<FcpRow>,
    pub longest: Vec<FcpRow>,
    pub teams: Vec<TeamRow>,
    pub idle_teams: usize,
}

#[derive(Template)]
#[template(path = "teams.html")]
pub(crate) struct TeamsPage {
    pub layout: Layout,
    pub teams: Vec<TeamRow>,
}

#[derive(Template)]
#[template(path = "team.html")]
pub(crate) struct TeamPage {
    pub layout: Layout,
    pub name: String,
    pub label: String,
    pub ping: String,
    pub members: usize,
    pub unlisted: bool,
    pub median_wait: String,
    pub next_end: String,
    pub concerns: usize,
    pub reverted: usize,
    pub roster: Vec<PersonRow>,
    pub in_fcp: Vec<FcpRow>,
    pub proposed: Vec<FcpRow>,
    pub followup: Vec<FcpRow>,
    pub decisions: Vec<DecisionRow>,
    pub decision_count: usize,
    /// The history page, relative to this one.
    pub history_href: String,
}

#[derive(Template)]
#[template(path = "decisions.html")]
pub(crate) struct DecisionsPage {
    pub layout: Layout,
    pub name: String,
    pub team_href: String,
    pub decisions: Vec<DecisionRow>,
}

#[derive(Template)]
#[template(path = "process.html")]
pub(crate) struct ProcessPage {
    pub layout: Layout,
    pub since: String,
    pub overall: ProcessRow,
    pub recent: Vec<ProcessRow>,
    pub all_time: Vec<ProcessRow>,
    pub years: Vec<YearRow>,
    /// Large teams, on a shared scale.
    pub trends: Vec<TeamTrend>,
}

pub(crate) struct TeamTrend {
    pub name: String,
    pub href: String,
    /// `36% in 2017 → 1% in 2026`, from the first and last charted years.
    pub summary: String,
    pub years: Vec<YearRow>,
}

/// FCPs whose comment period ended in one year, by disposition.
pub(crate) struct YearRow {
    pub year: i16,
    pub decided: usize,
    pub merge: Share,
    pub close: Share,
    pub postpone: Share,
    /// Closed or postponed.
    pub rejected: Share,
    pub charted: bool,
    /// Bar height, in percent of the chart, so the tallest bar leaves room for its label.
    pub height: u8,
}

pub(crate) struct Share {
    pub percent: String,
    pub of: String,
}

impl Share {
    fn new(k: usize, n: usize) -> Self {
        Self {
            percent: percent(k, n),
            of: format!("{k} of {n}"),
        }
    }
}

/// Finished FCPs of one team, or of all of them.
pub(crate) struct ProcessRow {
    pub name: String,
    pub href: String,
    pub label: String,
    pub decided: usize,
    /// Median whole days from the issue's opening to the proposal.
    pub before: String,
    /// Median whole days from proposal to the comment period's first start.
    pub wait: i64,
    /// Median whole days from the comment period's end to the issue closing,
    /// over issues already closed.
    pub after: String,
    pub unanimous: String,
    pub unanimous_of: String,
    pub reverted: String,
    pub reverted_of: String,
    /// Closed or postponed.
    pub rejected: Share,
}

#[derive(Template)]
#[template(path = "about.html")]
pub(crate) struct AboutPage {
    pub layout: Layout,
}

#[derive(Template)]
#[template(path = "followup.html")]
pub(crate) struct FollowupPage {
    pub layout: Layout,
    pub rows: Vec<FcpRow>,
}

#[derive(Template)]
#[template(path = "concerns.html")]
pub(crate) struct ConcernsPage {
    pub layout: Layout,
    pub only_blockers: usize,
    pub oldest: Option<ConcernRow>,
    pub by_departed: usize,
    pub filters: Vec<Filter>,
    pub rows: Vec<ConcernRow>,
}

/// A team to filter the concerns table by.
pub(crate) struct Filter {
    pub label: String,
    pub name: String,
    pub count: usize,
}

#[derive(Template)]
#[template(path = "people.html")]
pub(crate) struct PeoplePage {
    pub layout: Layout,
    pub people: Vec<PersonRow>,
}

#[derive(Template)]
#[template(path = "person.html")]
pub(crate) struct PersonPage {
    pub layout: Layout,
    pub name: String,
    pub login: String,
    /// The person's feed, beside the page.
    pub feed: String,
    pub initials: String,
    pub teams: Vec<Link>,
    pub to_review: Vec<FcpRow>,
    pub concerns: Vec<ConcernRow>,
    pub proposed: Vec<FcpRow>,
    pub decided: usize,
}

#[derive(Template)]
#[template(path = "fcp.html")]
pub(crate) struct FcpPage {
    pub layout: Layout,
    pub issue: String,
    pub full_id: String,
    pub url: String,
    pub title: String,
    pub state: &'static str,
    pub fcps: Vec<FcpDetail>,
}

pub(crate) struct FcpDetail {
    pub anchor: String,
    pub chips: Vec<Chip>,
    pub team_links: Vec<Link>,
    pub initiator: Link,
    pub proposed: String,
    pub timeline: Vec<Event>,
    pub concerns: Vec<ConcernDetail>,
    pub waiting: Vec<String>,
    pub signoffs: Vec<Signoff>,
    pub approved: usize,
    pub status_url: String,
    pub frozen_note: bool,
}

pub(crate) struct Event {
    pub when: String,
    pub url: Option<String>,
    /// Pre-escaped HTML.
    pub html: String,
    pub note: Option<&'static str>,
    pub dim: bool,
}

pub(crate) struct ConcernDetail {
    pub name: String,
    pub active: bool,
    pub raised: String,
    pub resolved: String,
}

pub(crate) struct Signoff {
    pub href: String,
    pub login: String,
    pub approved: bool,
    pub proposer: bool,
    pub left: bool,
}

struct Ctx<'a> {
    ix: Index<'a>,
    now: Timestamp,
    as_of: String,
}

pub(crate) fn render(data: &Dataset, now: Timestamp) -> anyhow::Result<Vec<Page>> {
    let ctx = Ctx {
        ix: Index::new(data),
        now,
        as_of: date_time(data.as_of),
    };
    let mut pages = vec![
        page("", ctx.overview())?,
        page("concerns/", ctx.concerns_page())?,
        page("followup/", ctx.followup_page())?,
        page("process/", ctx.process_page("../"))?,
        // Keep the previously shared URL working without adding it to navigation.
        Page {
            path: "process.html".into(),
            content: ctx.process_page("./").render()?.into_bytes(),
        },
        page(
            "about/",
            AboutPage {
                layout: ctx.layout("../", "About", ""),
            },
        )?,
        page("teams/", ctx.teams_page())?,
        page("people/", ctx.people_page())?,
        Page {
            path: "search.json".to_owned(),
            content: ctx.search_index().into_bytes(),
        },
    ];
    for team in &data.teams {
        let label = team.label.as_str();
        pages.push(page(&team_path(label), ctx.team_page(team))?);
        if ctx.decided(ctx.ix.fcps_of_team(label)).len() > RECENT_DECISIONS {
            pages.push(page(&history_path(label), ctx.decisions_page(team))?);
        }
    }
    for login in people(data) {
        pages.push(page(
            &person_path(login.as_str()),
            ctx.person_page(login.as_str()),
        )?);
    }
    let issues: BTreeSet<&IssueRef> = data.fcps.iter().map(|f| &f.issue).collect();
    for id in issues {
        pages.push(page(&fcp_path(id), ctx.fcp_page(id))?);
    }
    Ok(pages)
}

fn page(path: &str, template: impl Template) -> anyhow::Result<Page> {
    Ok(Page {
        path: format!("{path}index.html"),
        content: template.render()?.into_bytes(),
    })
}

pub(crate) fn fcp_path(id: &IssueRef) -> String {
    format!("fcp/{}/{}/", id.repo, id.number)
}

pub(crate) fn team_path(label: &str) -> String {
    format!("teams/{label}/")
}

fn history_path(label: &str) -> String {
    format!("teams/{label}/decisions/")
}

/// Everyone with a page: anyone named on an FCP, and team members,
/// spelled as on GitHub when rfcbot saw them.
pub(crate) fn people(data: &Dataset) -> BTreeSet<&Login> {
    let mut people = BTreeSet::new();
    for f in &data.fcps {
        people.insert(&f.initiator);
        people.extend(f.reviews.iter().map(|r| &r.reviewer));
        for c in &f.concerns {
            people.extend(c.raised.as_ref().map(|a| &a.by));
            if let ConcernState::Resolved {
                resolution: Some(a),
            } = &c.state
            {
                people.insert(&a.by);
            }
        }
        for t in &f.transitions {
            if let TransitionKind::Cancelled { by } = &t.kind {
                people.insert(by);
            }
        }
    }
    people.extend(data.teams.iter().flat_map(|t| &t.members));
    people
}

/// Lowercased, since logins are case-insensitive but paths are not.
pub(crate) fn person_path(login: &str) -> String {
    format!("people/{}/", login.to_ascii_lowercase())
}

fn median_days(mut waits: Vec<i64>) -> String {
    if waits.is_empty() {
        return "none waiting".to_owned();
    }
    waits.sort_unstable();
    format!("median wait {} days", thousands(waits[waits.len() / 2]))
}

impl<'a> Ctx<'a> {
    fn layout(&self, root: &'static str, title: impl Into<String>, nav: &'static str) -> Layout {
        Layout {
            root,
            title: title.into(),
            nav,
            as_of: self.as_of.clone(),
            built: self.now.as_second(),
        }
    }

    fn fcps(&self) -> &'a [Fcp] {
        &self.ix.data.fcps
    }

    fn issue(&self, id: &IssueRef) -> Option<&'a Issue> {
        self.ix.issue(id)
    }

    fn name(&self, login: &str) -> String {
        self.ix
            .person(login)
            .and_then(|p| p.name.clone())
            .unwrap_or_else(|| login.to_owned())
    }

    fn team_name(&self, label: &str) -> String {
        self.ix
            .team(label)
            .map_or_else(|| label.to_owned(), |t| t.name.clone())
    }

    fn teams_text(&self, fcp: &Fcp) -> String {
        match fcp.teams.as_slice() {
            [] => "Unknown".to_owned(),
            [one] => self.team_name(one.as_str()),
            many => format!("{} teams", many.len()),
        }
    }

    fn is_reverted(fcp: &Fcp) -> bool {
        fcp.status() == Status::Proposed
            && fcp
                .transitions
                .iter()
                .any(|t| matches!(t.kind, TransitionKind::Reverted { .. }))
    }

    fn status_chip(status: Status) -> Chip {
        match status {
            Status::Proposed => Chip::new("c-prop", "proposed"),
            Status::InFcp { .. } => Chip::new("c-fcp", "in FCP"),
            Status::Finished { .. } => Chip::new("c-done", "finished"),
            Status::Cancelled { .. } => Chip::new("c-sign", "cancelled"),
        }
    }

    /// Show the deadline with the days left, or mark it due if rfcbot is late.
    fn ends(&self, ends_at: Timestamp) -> String {
        let left = ends_at.duration_since(self.now);
        if left.is_negative() {
            let when = date(ends_at);
            format!("{when} · due")
        } else {
            let day = SignedDuration::from_hours(24).as_secs();
            let days = (left.as_secs() + day - 1) / day;
            format!("{} · {days}d", date(ends_at))
        }
    }

    fn waiting_chips(&self, fcp: &'a Fcp) -> Vec<Chip> {
        let mut chips = Vec::new();
        for wait in self.ix.waiting_on(fcp) {
            match wait {
                WaitingOn::Concerns(concerns) => {
                    for c in concerns.iter().take(2) {
                        chips.push(Chip::new("c-concern", c.name.clone()));
                    }
                    if concerns.len() > 2 {
                        chips.push(Chip::new("c-concern", format!("+{}", concerns.len() - 2)));
                    }
                }
                WaitingOn::SignOffs { needed, .. } => {
                    // Departed reviewers' boxes count but are unlikely to be ticked.
                    let more = plural(needed, "more sign-off", "more sign-offs");
                    let text = match self.ix.departed_reviewers(fcp).as_slice() {
                        [] => more,
                        [one] => format!("{more}; {one} left the team"),
                        many => format!("{more}; {} left the team", many.len()),
                    };
                    chips.push(Chip::new("c-sign", text));
                }
                WaitingOn::Clock { ends_at } => {
                    chips.push(Chip::new("c-fcp", format!("ends {}", self.ends(ends_at))));
                }
                WaitingOn::Followup => chips.push(Chip::new("c-done", "needs merge or close")),
            }
        }
        chips
    }

    fn row(&self, fcp: &'a Fcp) -> FcpRow {
        let issue = self.issue(&fcp.issue);
        let status = fcp.status();
        let approved = fcp.approved_count();
        let reviewers = fcp.reviews.len();
        FcpRow {
            href: fcp_path(&fcp.issue),
            issue: short_issue(&fcp.issue),
            title: issue.map_or_else(String::new, |i| title_html(&i.title)),
            teams: self.teams_text(fcp),
            team_labels: fcp
                .teams
                .iter()
                .map(|t| t.as_str())
                .collect::<Vec<_>>()
                .join(" "),
            disposition: fcp.disposition.as_str(),
            status: Self::status_chip(status),
            age: format!("{}d", thousands(days(fcp.proposed_at, self.now))),
            approved,
            reviewers,
            percent: (approved * 100).checked_div(reviewers).unwrap_or(0),
            waiting: self.waiting_chips(fcp),
            ends: match status {
                Status::InFcp { ends_at, .. } => self.ends(ends_at),
                Status::Finished { at } | Status::Cancelled { at } => date(at),
                Status::Proposed => String::new(),
            },
            ends_key: match status {
                Status::InFcp { ends_at: at, .. }
                | Status::Finished { at }
                | Status::Cancelled { at } => at.as_second(),
                Status::Proposed => 0,
            },
        }
    }

    fn rows(&self, fcps: impl IntoIterator<Item = &'a Fcp>) -> Vec<FcpRow> {
        fcps.into_iter().map(|f| self.row(f)).collect()
    }

    fn concern_row(&self, fcp: &'a Fcp, concern: &'a Concern) -> ConcernRow {
        let others = fcp.active_concerns().count() - 1;
        let needed = fcp.approvals_needed();
        let sign_offs = plural(needed, "sign-off", "sign-offs");
        let blocks = match (others, needed) {
            (0, 0) => "only blocker".to_owned(),
            (0, _) => format!("plus {sign_offs}"),
            (n, 0) => format!("with {}", plural(n, "other concern", "other concerns")),
            (n, _) => format!(
                "with {}, plus {sign_offs}",
                plural(n, "other concern", "other concerns")
            ),
        };
        let raiser = concern.raised.as_ref().map(|a| &a.by);
        ConcernRow {
            name: concern.name.clone(),
            by: raiser.map_or_else(|| "unknown".to_owned(), |l| l.to_string()),
            by_href: raiser.map_or_else(String::new, |l| person_path(l.as_str())),
            by_left: raiser.is_some_and(|l| self.ix.has_left(fcp, l)),
            age: concern.raised.as_ref().map_or_else(
                || "—".to_owned(),
                |a| format!("{}d", thousands(days(a.at, self.now))),
            ),
            fcp: self.row(fcp),
            blocks,
            only_blocker: others == 0 && needed == 0,
        }
    }

    /// Active concerns on proposals, oldest first.
    fn open_concerns(&self) -> Vec<(&'a Fcp, &'a Concern)> {
        let mut out: Vec<_> = self
            .fcps()
            .iter()
            .filter(|f| f.status() == Status::Proposed)
            .flat_map(|f| f.active_concerns().map(move |c| (f, c)))
            .collect();
        out.sort_by_key(|(f, c)| c.raised.as_ref().map_or(f.proposed_at, |a| a.at));
        out
    }

    fn team_row(&self, team: &'a Team) -> TeamRow {
        let fcps: Vec<&Fcp> = self.ix.fcps_of_team(team.label.as_str()).collect();
        TeamRow {
            href: team_path(team.label.as_str()),
            name: team.name.clone(),
            label: team.label.to_string(),
            members: if team.unlisted {
                "—".to_owned()
            } else {
                team.members.len().to_string()
            },
            proposed: fcps
                .iter()
                .filter(|f| f.status() == Status::Proposed)
                .count(),
            in_fcp: fcps
                .iter()
                .filter(|f| matches!(f.status(), Status::InFcp { .. }))
                .count(),
            concerns: fcps
                .iter()
                .filter(|f| f.status() == Status::Proposed)
                .map(|f| f.active_concerns().count())
                .sum(),
            decisions: fcps
                .iter()
                .filter(|f| matches!(f.status(), Status::Finished { .. }))
                .count(),
        }
    }

    fn overview(&self) -> Overview {
        let proposed: Vec<&Fcp> = self
            .fcps()
            .iter()
            .filter(|f| f.status() == Status::Proposed)
            .collect();
        let mut in_fcp: Vec<(Timestamp, &Fcp)> = self
            .fcps()
            .iter()
            .filter_map(|f| match f.status() {
                Status::InFcp { ends_at, .. } => Some((ends_at, f)),
                _ => None,
            })
            .collect();
        in_fcp.sort_by_key(|(t, _)| *t);
        let week = self.now + SignedDuration::from_hours(7 * 24);

        let (mut only_concern, mut both, mut only_signoffs, mut neither) = (0, 0, 0, 0);
        for f in &proposed {
            match (
                f.active_concerns().next().is_some(),
                f.approvals_needed() > 0,
            ) {
                (true, false) => only_concern += 1,
                (true, true) => both += 1,
                (false, true) => only_signoffs += 1,
                (false, false) => neither += 1,
            }
        }
        let total = proposed.len().max(1) as f64;
        let breakdown = [
            ("seg-concern", only_concern, "only a concern"),
            ("seg-both", both, "a concern and sign-offs"),
            ("seg-signoffs", only_signoffs, "only sign-offs"),
            ("seg-none", neither, "nothing rfcbot tracks"),
        ]
        .into_iter()
        .filter(|(_, n, _)| *n > 0)
        .map(|(class, count, label)| Segment {
            class,
            percent: (count as f64 * 1000.0 / total).round() / 10.0,
            count,
            label,
        })
        .collect();

        let mut longest = proposed.clone();
        longest.sort_by_key(|f| f.proposed_at);
        longest.truncate(LONGEST_ROWS);

        let mut teams: Vec<TeamRow> = self
            .ix
            .data
            .teams
            .iter()
            .map(|t| self.team_row(t))
            .filter(|t| t.proposed + t.in_fcp > 0)
            .collect();
        teams.sort_by_key(|t| std::cmp::Reverse((t.proposed + t.in_fcp, t.concerns)));

        Overview {
            layout: self.layout("./", "Final comment periods", "overview"),
            proposed: proposed.len(),
            median_wait: median_days(
                proposed
                    .iter()
                    .map(|f| days(f.proposed_at, self.now))
                    .collect(),
            ),
            in_fcp: in_fcp.len(),
            ending_week: in_fcp.iter().filter(|(t, _)| *t <= week).count(),
            followup: self.followup(&self.decided(self.fcps().iter())).len(),
            concerns: proposed.iter().map(|f| f.active_concerns().count()).sum(),
            concern_fcps: only_concern + both,
            breakdown,
            departed_fcps: proposed
                .iter()
                .filter(|f| !self.ix.departed_reviewers(f).is_empty())
                .count(),
            ending: self.rows(in_fcp.iter().map(|(_, f)| *f)),
            longest: self.rows(longest),
            idle_teams: self.ix.data.teams.len() - teams.len(),
            teams,
        }
    }

    fn teams_page(&self) -> TeamsPage {
        let mut teams: Vec<TeamRow> = self
            .ix
            .data
            .teams
            .iter()
            .map(|t| self.team_row(t))
            .collect();
        teams.sort_by_key(|t| t.name.to_lowercase());
        TeamsPage {
            layout: self.layout("../", "Teams", "teams"),
            teams,
        }
    }

    fn team_page(&self, team: &'a Team) -> TeamPage {
        let label = team.label.as_str();
        let fcps: Vec<&Fcp> = self.ix.fcps_of_team(label).collect();
        let mut proposed: Vec<&Fcp> = fcps
            .iter()
            .copied()
            .filter(|f| f.status() == Status::Proposed)
            .collect();
        proposed.sort_by_key(|f| f.proposed_at);
        let mut in_fcp: Vec<(Timestamp, &Fcp)> = fcps
            .iter()
            .filter_map(|f| match f.status() {
                Status::InFcp { ends_at, .. } => Some((ends_at, *f)),
                _ => None,
            })
            .collect();
        in_fcp.sort_by_key(|(t, _)| *t);
        let decided = self.decided(fcps.iter().copied());
        let followup = self.followup(&decided);

        let members: Vec<&Login> = if team.unlisted {
            // No roster: list whoever rfcbot asked.
            let mut asked: Vec<&Login> = fcps
                .iter()
                .filter(|f| f.status().is_live())
                .flat_map(|f| f.reviews.iter().map(|r| &r.reviewer))
                .collect();
            asked.sort();
            asked.dedup();
            asked
        } else {
            team.members.iter().collect()
        };
        let mut roster: Vec<PersonRow> = members
            .into_iter()
            .map(|m| PersonRow {
                href: person_path(m.as_str()),
                name: self.name(m.as_str()),
                login: m.to_string(),
                teams: String::new(),
                to_review: proposed
                    .iter()
                    .filter(|f| f.pending_reviewers().any(|r| r == m))
                    .count(),
                concerns: proposed
                    .iter()
                    .flat_map(|f| f.active_concerns())
                    .filter(|c| c.raised.as_ref().is_some_and(|a| &a.by == m))
                    .count(),
                proposed: fcps
                    .iter()
                    .filter(|f| f.status().is_live() && &f.initiator == m)
                    .count(),
                percent: 0,
            })
            .collect();
        scale_bars(&mut roster);

        TeamPage {
            layout: self.layout("../../", team.name.clone(), "teams"),
            name: team.name.clone(),
            label: label.to_owned(),
            ping: team.ping.clone(),
            members: team.members.len(),
            unlisted: team.unlisted,
            median_wait: median_days(
                proposed
                    .iter()
                    .map(|f| days(f.proposed_at, self.now))
                    .collect(),
            ),
            next_end: in_fcp.first().map_or_else(
                || "none running".to_owned(),
                |(t, _)| format!("next ends {}", self.ends(*t)),
            ),
            concerns: proposed.iter().map(|f| f.active_concerns().count()).sum(),
            reverted: proposed.iter().filter(|f| Self::is_reverted(f)).count(),
            roster,
            in_fcp: self.rows(in_fcp.iter().map(|(_, f)| *f)),
            proposed: self.rows(proposed),
            followup: self.rows(followup),
            decisions: self.decision_rows(&decided[..decided.len().min(RECENT_DECISIONS)]),
            decision_count: decided.len(),
            history_href: "decisions/".into(),
        }
    }

    fn decisions_page(&self, team: &'a Team) -> DecisionsPage {
        DecisionsPage {
            layout: self.layout("../../../", format!("{} decisions", team.name), "teams"),
            name: team.name.clone(),
            team_href: "../".into(),
            decisions: self.decision_rows(&self.decided(self.ix.fcps_of_team(team.label.as_str()))),
        }
    }

    fn process_page(&self, root: &'static str) -> ProcessPage {
        let since = self.now - SignedDuration::from_hours(365 * 24);
        let finished = |fcps: &mut dyn Iterator<Item = &'a Fcp>, from: Timestamp| {
            fcps.filter_map(|f| f.outcome().map(|o| (f, o)))
                .filter(|(_, o)| o.finished_at >= from)
                .collect::<Vec<_>>()
        };
        let by_team = |from: Timestamp| {
            let mut rows: Vec<ProcessRow> = self
                .ix
                .data
                .teams
                .iter()
                .filter_map(|t| {
                    let label = t.label.as_str();
                    let fcps = finished(&mut self.ix.fcps_of_team(label), from);
                    (!fcps.is_empty()).then(|| {
                        self.process_row(t.name.clone(), team_path(label), label.to_owned(), &fcps)
                    })
                })
                .collect();
            rows.sort_by(|a, b| {
                (b.decided, a.name.to_lowercase()).cmp(&(a.decided, b.name.to_lowercase()))
            });
            rows
        };
        let overall = finished(&mut self.fcps().iter(), since);
        let counts = year_counts(&finished(&mut self.fcps().iter(), Timestamp::MIN));
        let span: Vec<i16> = match (counts.keys().next(), counts.keys().next_back()) {
            (Some(&first), Some(&last)) => (first..=last).collect(),
            _ => Vec::new(),
        };
        let years = year_rows(&counts, &span, max_share(counts.values()));
        let mut large: Vec<(&Team, BTreeMap<i16, Counts>, usize)> = self
            .ix
            .data
            .teams
            .iter()
            .filter_map(|t| {
                let fcps = finished(&mut self.ix.fcps_of_team(t.label.as_str()), Timestamp::MIN);
                (fcps.len() >= TREND_FROM).then(|| (t, year_counts(&fcps), fcps.len()))
            })
            .collect();
        large.sort_by_key(|(_, _, n)| std::cmp::Reverse(*n));
        let shared = max_share(large.iter().flat_map(|(_, c, _)| c.values()));
        let trends = large
            .into_iter()
            .map(|(t, c, _)| {
                let years = year_rows(&c, &span, shared);
                let point = |y: &YearRow| format!("{} in {}", y.rejected.percent, y.year);
                let mut charted = years.iter().filter(|y| y.charted);
                let summary = match (charted.next(), charted.next_back()) {
                    (Some(a), Some(b)) => format!("{} → {}", point(a), point(b)),
                    (Some(a), None) => point(a),
                    _ => String::new(),
                };
                TeamTrend {
                    name: t.name.clone(),
                    href: team_path(t.label.as_str()),
                    summary,
                    years,
                }
            })
            .collect();
        ProcessPage {
            layout: self.layout(root, "How FCPs go", "overview"),
            since: date(since),
            overall: self.process_row("All teams".into(), String::new(), String::new(), &overall),
            recent: by_team(since),
            all_time: by_team(Timestamp::MIN),
            years,
            trends,
        }
    }

    fn process_row(
        &self,
        name: String,
        href: String,
        label: String,
        fcps: &[(&Fcp, Outcome)],
    ) -> ProcessRow {
        let n = fcps.len();
        let issues = || {
            fcps.iter()
                .filter_map(|(f, o)| Some((f, o, self.ix.issue(&f.issue)?)))
        };
        let before = issues()
            .map(|(f, _, i)| days(i.created_at, f.proposed_at))
            .collect();
        let after = issues()
            .filter_map(|(_, o, i)| {
                i.closed_at
                    .filter(|&c| c >= o.finished_at)
                    .map(|c| days(o.finished_at, c))
            })
            .collect();
        let wait = fcps
            .iter()
            .map(|(f, o)| days(f.proposed_at, o.started_at))
            .collect();
        let unanimous = fcps.iter().filter(|(_, o)| o.unanimous).count();
        let reverted = fcps.iter().filter(|(_, o)| o.reverted).count();
        let rejected = fcps
            .iter()
            .filter(|(f, _)| f.disposition != Disposition::Merge)
            .count();
        ProcessRow {
            name,
            href,
            label,
            decided: n,
            before: median(before).map_or("—".to_owned(), |d| d.to_string()),
            wait: median(wait).unwrap_or_default(),
            after: median(after).map_or("—".to_owned(), |d| d.to_string()),
            unanimous: percent(unanimous, n),
            unanimous_of: format!("{unanimous} of {n}"),
            reverted: percent(reverted, n),
            reverted_of: format!("{reverted} of {n}"),
            rejected: Share::new(rejected, n),
        }
    }

    fn followup_page(&self) -> FollowupPage {
        let decided = self.decided(self.fcps().iter());
        FollowupPage {
            layout: self.layout("../", "Finished, issue still open", "overview"),
            rows: self.rows(self.followup(&decided)),
        }
    }

    /// The finished ones among `fcps`, newest first.
    fn decided(&self, fcps: impl Iterator<Item = &'a Fcp>) -> Vec<(Timestamp, &'a Fcp)> {
        let mut decided: Vec<(Timestamp, &Fcp)> = fcps
            .filter_map(|f| match f.status() {
                Status::Finished { at } => Some((at, f)),
                _ => None,
            })
            .collect();
        decided.sort_by_key(|(t, _)| std::cmp::Reverse(*t));
        decided
    }

    /// Those of `decided` still awaiting follow-up, oldest first.
    fn followup(&self, decided: &[(Timestamp, &'a Fcp)]) -> Vec<&'a Fcp> {
        decided
            .iter()
            .rev()
            .map(|(_, f)| *f)
            .filter(|f| self.ix.waiting_on(f).contains(&WaitingOn::Followup))
            .collect()
    }

    fn decision_rows(&self, decided: &[(Timestamp, &Fcp)]) -> Vec<DecisionRow> {
        decided
            .iter()
            .map(|(at, f)| DecisionRow {
                href: fcp_path(&f.issue),
                issue: short_issue(&f.issue),
                title: self
                    .issue(&f.issue)
                    .map_or_else(String::new, |i| title_html(&i.title)),
                disposition: f.disposition.as_str(),
                at: date(*at),
                at_key: at.as_second(),
            })
            .collect()
    }

    fn concerns_page(&self) -> ConcernsPage {
        let concerns = self.open_concerns();
        let rows: Vec<ConcernRow> = concerns
            .iter()
            .rev()
            .map(|(f, c)| self.concern_row(f, c))
            .collect();
        ConcernsPage {
            layout: self.layout("../", "Open concerns", "concerns"),
            only_blockers: rows.iter().filter(|r| r.only_blocker).count(),
            oldest: concerns
                .iter()
                .find(|(_, c)| c.raised.is_some())
                .map(|(f, c)| self.concern_row(f, c)),
            by_departed: rows.iter().filter(|r| r.by_left).count(),
            filters: self.filters(&rows),
            rows,
        }
    }

    /// Teams with open concerns, most first.
    fn filters(&self, rows: &[ConcernRow]) -> Vec<Filter> {
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        for r in rows {
            for label in r.fcp.team_labels.split_whitespace() {
                *counts.entry(label).or_default() += 1;
            }
        }
        let mut filters: Vec<Filter> = counts
            .into_iter()
            .map(|(label, count)| Filter {
                label: label.to_owned(),
                name: self.team_name(label),
                count,
            })
            .collect();
        filters.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.name.cmp(&b.name)));
        filters
    }

    /// What the header search offers, as JSON.
    ///
    /// FCPs are one per issue, by its latest proposal: live ones first, then most recently active.
    fn search_index(&self) -> String {
        let mut latest: BTreeMap<&IssueRef, &Fcp> = BTreeMap::new();
        for f in self.fcps() {
            let entry = latest.entry(&f.issue).or_insert(f);
            if f.proposed_at > entry.proposed_at {
                *entry = f;
            }
        }
        let mut fcps: Vec<&Fcp> = latest.into_values().collect();
        let active = |f: &Fcp| f.transitions.last().map_or(f.proposed_at, |t| t.at);
        fcps.sort_by_key(|f| (!f.status().is_live(), std::cmp::Reverse(active(f))));
        let mut teams: Vec<&Team> = self.ix.data.teams.iter().collect();
        teams.sort_by_key(|t| t.name.to_lowercase());
        let index = serde_json::json!({
            "teams": teams.iter().map(|t| serde_json::json!({
                "name": t.name,
                "href": team_path(t.label.as_str()),
            })).collect::<Vec<_>>(),
            "people": people(self.ix.data).into_iter().map(|l| serde_json::json!({
                "login": l.as_str(),
                "name": self.name(l.as_str()),
                "href": person_path(l.as_str()),
            })).collect::<Vec<_>>(),
            "fcps": fcps.iter().map(|f| {
                let chip = Self::status_chip(f.status());
                serde_json::json!({
                    "ref": f.issue.to_string(),
                    "short": short_issue(&f.issue),
                    "title": self.ix.issue(&f.issue).map_or("", |i| i.title.as_str()),
                    "href": fcp_path(&f.issue),
                    "teams": f.teams.iter().map(|t| self.team_name(t.as_str())).collect::<Vec<_>>().join(", "),
                    "status": chip.text,
                    "chip": chip.class,
                })
            }).collect::<Vec<_>>(),
        });
        let mut json = serde_json::to_string(&index).expect("JSON values serialize");
        json.push('\n');
        json
    }

    fn person_row(&self, login: &str) -> PersonRow {
        let queue = self.ix.queue(login);
        PersonRow {
            href: person_path(login),
            name: self.name(login),
            login: login.to_owned(),
            teams: self
                .ix
                .teams_of(login)
                .map(|t| t.name.as_str())
                .collect::<Vec<_>>()
                .join(", "),
            to_review: queue.to_review.len(),
            concerns: queue.concerns.len(),
            proposed: queue.proposed.len(),
            percent: 0,
        }
    }

    fn people_page(&self) -> PeoplePage {
        let mut people: Vec<PersonRow> = people(self.ix.data)
            .into_iter()
            .map(|l| self.person_row(l.as_str()))
            .filter(|p| !p.teams.is_empty() || p.to_review + p.concerns + p.proposed > 0)
            .collect();
        people.sort_by(|a, b| {
            (b.to_review, b.concerns, b.proposed)
                .cmp(&(a.to_review, a.concerns, a.proposed))
                .then_with(|| a.login.to_lowercase().cmp(&b.login.to_lowercase()))
        });
        scale_bars(&mut people);
        PeoplePage {
            layout: self.layout("../", "People", "people"),
            people,
        }
    }

    fn person_page(&self, login: &'a str) -> PersonPage {
        let queue = self.ix.queue(login);
        let name = self.name(login);
        let initials = name
            .split_whitespace()
            .filter_map(|w| w.chars().next())
            .take(2)
            .collect::<String>()
            .to_uppercase();
        let mut to_review = queue.to_review;
        to_review.sort_by_key(|f| f.proposed_at);
        PersonPage {
            layout: self.layout("../../", name.clone(), "people"),
            login: login.to_owned(),
            feed: format!("../{}.xml", login.to_ascii_lowercase()),
            initials,
            teams: self
                .ix
                .teams_of(login)
                .map(|t| Link {
                    href: team_path(t.label.as_str()),
                    text: t.name.clone(),
                })
                .collect(),
            to_review: self.rows(to_review),
            concerns: queue
                .concerns
                .iter()
                .map(|(f, c)| self.concern_row(f, c))
                .collect(),
            proposed: self.rows(queue.proposed),
            decided: self
                .fcps()
                .iter()
                .filter(|f| {
                    f.initiator.matches(login) && matches!(f.status(), Status::Finished { .. })
                })
                .count(),
            name,
        }
    }

    fn fcp_page(&self, id: &IssueRef) -> FcpPage {
        let issue = self.issue(id);
        let mut fcps: Vec<&Fcp> = self.fcps().iter().filter(|f| &f.issue == id).collect();
        fcps.sort_by_key(|f| std::cmp::Reverse(f.status_comment));
        let title = issue.map_or("", |i| i.title.as_str());
        FcpPage {
            layout: self.layout("../../../../", format!("{} {title}", short_issue(id)), ""),
            issue: short_issue(id),
            full_id: id.to_string(),
            url: id.url(),
            title: title_html(title),
            state: match issue.map(|i| (i.kind, i.state)) {
                Some((_, IssueState::Merged)) => "merged",
                Some((_, IssueState::Closed)) => "closed",
                _ => "open",
            },
            fcps: fcps.into_iter().map(|f| self.fcp_detail(f)).collect(),
        }
    }

    fn person_link(login: &Login) -> String {
        format!(
            r#"<a href="../../../../{}">{}</a>"#,
            person_path(login.as_str()),
            esc(login.as_str())
        )
    }

    fn fcp_detail(&self, fcp: &'a Fcp) -> FcpDetail {
        let status = fcp.status();
        let departed = self.ix.departed_reviewers(fcp);
        let mut chips = vec![Self::status_chip(status)];
        if Self::is_reverted(fcp) {
            chips.push(Chip::new("c-fcp", "back from FCP"));
        }
        chips.push(Chip::new(
            "c-sign",
            format!("to {}", fcp.disposition.as_str()),
        ));
        if fcp.teams_source == TeamsSource::IssueLabels {
            chips.push(Chip::new("c-sign", "teams from issue labels"));
        }

        let chip =
            |class: &str, text: &str| format!(r#"<span class="chip {class}">{}</span>"#, esc(text));
        let mut timeline = vec![(
            fcp.proposed_at,
            Event {
                when: date(fcp.proposed_at),
                url: fcp.initiating_comment.map(|c| fcp.issue.comment_url(c)),
                html: format!(
                    "<strong>Proposed</strong> by {}, to {}",
                    Self::person_link(&fcp.initiator),
                    fcp.disposition.as_str()
                ),
                note: None,
                dim: false,
            },
        )];
        for c in &fcp.concerns {
            if let Some(a) = &c.raised {
                timeline.push((
                    a.at,
                    Event {
                        when: date(a.at),
                        url: Some(fcp.issue.comment_url(a.comment)),
                        html: format!(
                            "{} raised {}",
                            Self::person_link(&a.by),
                            chip("c-concern", &c.name)
                        ),
                        note: None,
                        dim: false,
                    },
                ));
            }
            if let ConcernState::Resolved {
                resolution: Some(a),
            } = &c.state
            {
                timeline.push((
                    a.at,
                    Event {
                        when: date(a.at),
                        url: Some(fcp.issue.comment_url(a.comment)),
                        html: format!(
                            "{} resolved {}",
                            Self::person_link(&a.by),
                            chip("c-sign", &c.name)
                        ),
                        note: None,
                        dim: true,
                    },
                ));
            }
        }
        for t in &fcp.transitions {
            let (html, note) = match &t.kind {
                TransitionKind::Started => ("<strong>Entered FCP</strong>".to_owned(), None),
                TransitionKind::Reverted { concern } => (
                    format!(
                        "<strong>Back to review</strong> over {}",
                        chip("c-concern", concern)
                    ),
                    Some("Inferred: rfcbot posts no comment when this happens."),
                ),
                TransitionKind::Finished => ("<strong>FCP finished</strong>".to_owned(), None),
                TransitionKind::Cancelled { by } => (
                    format!("<strong>Cancelled</strong> by {}", Self::person_link(by)),
                    None,
                ),
                TransitionKind::IssueClosed => (
                    "<strong>Dropped</strong>: the issue was closed".to_owned(),
                    Some("Inferred: rfcbot cancels silently when an issue closes."),
                ),
            };
            timeline.push((
                t.at,
                Event {
                    when: date(t.at),
                    url: None,
                    html,
                    note,
                    dim: false,
                },
            ));
        }
        timeline.sort_by_key(|(at, _)| *at);
        let mut timeline: Vec<Event> = timeline.into_iter().map(|(_, e)| e).collect();
        match status {
            Status::Proposed => timeline.push(Event {
                when: "now".to_owned(),
                url: None,
                html: format!(
                    "Still waiting, {} days after the proposal",
                    thousands(days(fcp.proposed_at, self.now))
                ),
                note: None,
                dim: true,
            }),
            Status::InFcp { ends_at, .. } => timeline.push(Event {
                when: date(ends_at),
                url: None,
                html: "The comment period ends".to_owned(),
                note: None,
                dim: true,
            }),
            Status::Finished { .. } | Status::Cancelled { .. } => {}
        }

        let mut waiting = Vec::new();
        for wait in self.ix.waiting_on(fcp) {
            match wait {
                WaitingOn::Concerns(concerns) => {
                    for c in concerns {
                        waiting.push(match &c.raised {
                            Some(a) => format!(
                                "{} from {}, open {} days. Only they can resolve it.",
                                chip("c-concern", &c.name),
                                Self::person_link(&a.by),
                                thousands(days(a.at, self.now))
                            ),
                            None => format!("{} is unresolved.", chip("c-concern", &c.name)),
                        });
                    }
                    if fcp.approvals_needed() == 0 {
                        waiting.push(
                            "Sign-offs are enough: once concerns are resolved, the 10-day FCP starts."
                                .to_owned(),
                        );
                    }
                }
                WaitingOn::SignOffs { needed, candidates } => waiting.push(format!(
                    "{} needed, from any of {}.",
                    plural(needed, "more sign-off", "more sign-offs"),
                    candidates
                        .iter()
                        .map(|l| Self::person_link(l))
                        .collect::<Vec<_>>()
                        .join(", ")
                )),
                WaitingOn::Clock { ends_at } => waiting.push(format!(
                    "The comment period ends {}.",
                    esc(&self.ends(ends_at))
                )),
                WaitingOn::Followup => waiting.push(
                    "The comment period finished; the issue still needs to be merged or closed."
                        .to_owned(),
                ),
            }
        }
        if waiting.is_empty() {
            waiting.push(
                match status {
                    Status::Proposed => {
                        "Nothing rfcbot tracks; it starts the FCP at its next check."
                    }
                    Status::Finished { .. } => "Nothing: this FCP is decided.",
                    Status::Cancelled { .. } => "Nothing: this FCP was cancelled.",
                    Status::InFcp { .. } => "",
                }
                .to_owned(),
            );
        }

        FcpDetail {
            anchor: format!("fcp-{}", fcp.status_comment.0),
            chips,
            team_links: fcp
                .teams
                .iter()
                .map(|t| Link {
                    href: team_path(t.as_str()),
                    text: self.team_name(t.as_str()),
                })
                .collect(),
            initiator: Link {
                href: person_path(fcp.initiator.as_str()),
                text: fcp.initiator.to_string(),
            },
            proposed: format!(
                "{} · {} days ago",
                date(fcp.proposed_at),
                thousands(days(fcp.proposed_at, self.now))
            ),
            timeline,
            concerns: fcp
                .concerns
                .iter()
                .map(|c| ConcernDetail {
                    name: c.name.clone(),
                    active: c.state == ConcernState::Active,
                    raised: c
                        .raised
                        .as_ref()
                        .map_or_else(|| "—".to_owned(), |a| format!("{} · {}", a.by, date(a.at))),
                    resolved: match &c.state {
                        ConcernState::Active => "open".to_owned(),
                        ConcernState::Resolved {
                            resolution: Some(a),
                        } => format!("{} · {}", a.by, date(a.at)),
                        ConcernState::Resolved { resolution: None } => "resolved".to_owned(),
                    },
                })
                .collect(),
            waiting,
            signoffs: fcp
                .reviews
                .iter()
                .map(|r| Signoff {
                    href: person_path(r.reviewer.as_str()),
                    login: r.reviewer.to_string(),
                    approved: r.approved,
                    proposer: r.reviewer == fcp.initiator,
                    left: departed.contains(&&r.reviewer),
                })
                .collect(),
            approved: fcp.approved_count(),
            status_url: fcp.issue.comment_url(fcp.status_comment),
            frozen_note: !departed.is_empty(),
        }
    }
}

/// The upper median.
fn median(mut xs: Vec<i64>) -> Option<i64> {
    xs.sort_unstable();
    xs.get(xs.len() / 2).copied()
}

/// Merged, closed and postponed.
type Counts = [usize; 3];

fn year_counts(fcps: &[(&Fcp, Outcome)]) -> BTreeMap<i16, Counts> {
    let mut years: BTreeMap<i16, Counts> = BTreeMap::new();
    for (f, o) in fcps {
        let year = TimeZone::UTC.to_datetime(o.finished_at).year();
        let i = match f.disposition {
            Disposition::Merge => 0,
            Disposition::Close => 1,
            Disposition::Postpone => 2,
        };
        years.entry(year).or_default()[i] += 1;
    }
    years
}

fn rejected([merge, close, postpone]: Counts) -> f64 {
    match merge + close + postpone {
        0 => 0.0,
        n => (close + postpone) as f64 / n as f64,
    }
}

fn charted(counts: Counts) -> bool {
    counts.iter().sum::<usize>() >= CHARTED_FROM
}

/// The largest charted share, which the tallest bar shows.
fn max_share<'c>(counts: impl Iterator<Item = &'c Counts>) -> f64 {
    counts
        .copied()
        .filter(|&c| charted(c))
        .map(rejected)
        .fold(0.0, f64::max)
}

/// One row for every year in `span`, so charts sharing it line up.
fn year_rows(counts: &BTreeMap<i16, Counts>, span: &[i16], max: f64) -> Vec<YearRow> {
    span.iter()
        .map(|&year| {
            let counts @ [merge, close, postpone] = counts.get(&year).copied().unwrap_or_default();
            let n = merge + close + postpone;
            YearRow {
                year,
                decided: n,
                merge: Share::new(merge, n),
                close: Share::new(close, n),
                postpone: Share::new(postpone, n),
                rejected: Share::new(close + postpone, n),
                charted: charted(counts),
                height: if max > 0.0 {
                    (rejected(counts) / max * 85.0).round() as u8
                } else {
                    0
                },
            }
        })
        .collect()
}

fn percent(k: usize, n: usize) -> String {
    match n {
        0 => "—".to_owned(),
        _ => format!("{}%", (k * 100 + n / 2) / n),
    }
}

fn scale_bars(rows: &mut [PersonRow]) {
    let max = rows.iter().map(|r| r.to_review).max().unwrap_or(0);
    for r in rows {
        r.percent = (r.to_review * 100).checked_div(max).unwrap_or(0);
    }
}
