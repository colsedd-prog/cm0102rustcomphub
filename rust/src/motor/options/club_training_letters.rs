//! The letters of the training: a player who has too much of it, and once a month what came of it.
use super::opt_club::{day_json, json_day};
use super::*;

const MONTH: &str = "training_month";
const TOLD: &str = "training_told";

/// Whether nothing was told of a person in so many days; from now on it was.
unsafe fn new_of(person: i32, days: i32) -> bool {
    let day = |t: &Json| t.arr().get(1).and_then(json_day);
    let of = |t: &Json| t.arr().first().and_then(Json::int) == Some(person as i64);
    let mut told: Vec<Json> = recall(TOLD, |all| all.arr().to_vec());
    if told.iter().any(|t| of(t) && day(t).is_some_and(|d| today() - d < days)) {
        return false;
    }
    told.retain(|t| !of(t) && day(t).is_some_and(|d| today() - d < 60));
    told.push(vec![(person as i64).into(), day_json(today())].into());
    keep(TOLD, told.into());
    true
}

pub(crate) unsafe fn name(p: Staff) -> String {
    let mut text = [0u8; 200];
    exe::database_format_staff_name(p, text.as_mut_ptr() as u32, text.len() as u32, 1);
    central_names::text(text.as_ptr() as u32)
}

/// After a day.
pub(super) unsafe fn after(club: Club, plan: &Plan, came: Came) {
    let lang = language();
    for &(player, coach) in &came.complaints {
        if !new_of(player, 30) {
            continue;
        }
        let who = name(staff_at(player as i32));
        let mut links = vec![(who.clone(), Link::Person(player))];
        let way = if coach < 0 {
            String::new()
        } else {
            let with = name(staff_at(coach as i32));
            links.push((with.clone(), Link::Person(coach)));
            match lang {
                Lang::Pt => format!(" O jeito de {with} conduzir os treinos também não ajuda."),
                Lang::En => format!(" The way {with} runs the training does not help either."),
            }
        };
        let (title, text) = match lang {
            Lang::Pt => (format!("{who} reclama dos treinos"), format!("{who} está treinando mais do que aguenta e não consegue se recuperar.{way}\n\nA moral do jogador caiu. Assim ele não evolui e, se continuar, pode perder condição física. Um período de descanso ou de treino geral deve resolver.")),
            Lang::En => (format!("{who} complains about the training"), format!("{who} is training more than he can take, and does not recover.{way}\n\nThe player's morale is lower. Like this nothing gets better and, if it goes on, his body will pay for it. A session of rest, or of the general training, should settle it.")),
        };
        write(club, &title, &text, &links);
    }

    // the month so far
    let was = recall_of(MONTH, club);
    let start = json_day(was.get("from")).unwrap_or(today());
    let mut better: Vec<(i32, u32)> = was.get("better").arr().iter().filter_map(|g| Some((g.arr().first()?.int()? as i32, g.arr().get(1)?.int()? as u32))).filter(|b| b.1 < (ATTRIBUTES.len() as u32)).collect();
    better.extend(&came.better);
    if today() - start < 30 {
        let better: Vec<Json> = better.iter().map(|(p, k)| vec![(*p as i64).into(), (*k as i64).into()].into()).collect();
        return keep_of(MONTH, club, object([("from", day_json(start)), ("better", better.into())]));
    }
    keep_of(MONTH, club, object([("from", day_json(today()))]));
    linha(&format!("training: the month of {}: {} steps of {} players; {} over what they bear", central_mend::names(&[club.addr()]), better.len(),
        plan.players.iter().filter(|p| better.iter().any(|b| b.0 == p.id)).count(), plan.players.iter().filter(|p| p.over >= 7).count()));
    report(club, plan, &better, lang);
}

/// The report of the month: who went up and in what, who has too much, and who takes penalties.
unsafe fn report(club: Club, plan: &Plan, better: &[(i32, u32)], lang: Lang) {
    let mut links = Vec::new();
    let mut of = |id: i32| {
        let who = name(staff_at(id as i32));
        links.push((who.clone(), Link::Person(id)));
        who
    };
    let there = |id: i32| plan.players.iter().any(|p| p.id == id);
    let mut up: Vec<(i32, Vec<u32>)> = Vec::new();
    for &(id, k) in better.iter().filter(|b| there(b.0)) {
        match up.iter_mut().find(|u| u.0 == id) {
            Some(u) => u.1.push(k),
            None => up.push((id, vec![k])),
        }
    }
    up.sort_by_key(|u| (-(u.1.len() as i32), u.0));
    let mut lines = Vec::new();
    for (id, mut in_what) in up.into_iter().take(8) {
        in_what.sort_unstable();
        in_what.dedup();
        lines.push(format!("{}: {}", of(id), in_what.iter().map(|k| ATTRIBUTES[*k as usize].name[lang as u32 as usize].to_lowercase()).collect::<Vec<_>>().join(", ")));
    }
    let tired: Vec<String> = plan.players.iter().filter(|p| p.over >= 7).take(6).map(|p| of(p.id)).collect();
    // (a goalkeeper's are shown in another scale)
    let mut takers: Vec<(i32, i32)> = plan.players.iter().filter(|p| plays(staff_at(p.id as i32)) != GOALKEEPERS).map(|p| (-shown(staff_at(p.id as i32).player().addr(), &ATTRIBUTES[PENALTIES_AT as usize]), p.id)).collect();
    takers.sort_unstable();
    let takers: Vec<String> = takers.into_iter().take(5).map(|t| of(t.1)).collect();
    let (title, head) = match lang {
        Lang::Pt => ("Relatório dos treinos", ["Quem melhorou neste mês:", "Ninguém melhorou de forma visível neste mês.", "Treinando mais do que aguentam:", "Melhores batedores de pênalti:"]),
        Lang::En => ("The training report", ["Who got better this month:", "Nobody got visibly better this month.", "Training more than they can take:", "The best at penalties:"]),
    };
    let mut text = if lines.is_empty() { head[1].to_string() } else { format!("{}\n{}", head[0], lines.join("\n")) };
    if !tired.is_empty() {
        text += &format!("\n\n{} {}", head[2], tired.join("; "));
    }
    text += &format!("\n\n{} {}", head[3], takers.join("; "));
    write(club, title, &text, &links);
}
