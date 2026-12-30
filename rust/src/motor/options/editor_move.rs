//! The moves of the editor (`opt_editor`): somebody goes to another club, for a price, for nothing or on loan, comes back from a loan, or is
//! let go; and the box that asks for whom, where and how. The routines of the game do each of them, with its records, its money and its
//! news, but nobody is asked: not the clubs, not the player, not the window nor the rules for foreigners. A move cannot be undone.
use super::central_names::text as from_game;
use super::opt_club::{today, tr};
use super::opt_editor::*;
use super::opt_editor_fields::*;
use super::opt_editor_screen::{ended, left_alone, open_the_list, typing, under_the_mouse, Place};
use super::opt_screen::{button, entry, font_for, menu_of, text, AT_LEFT, BARE, BUTTON, CENTRE, FILLED, FRAMED};
use super::*;
use cm0102_central::database::bytes;
use cm0102_central::rounds::Day;

// The moves.

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum How {
    Buy,
    Free,
    Loan,
    Release,
    Recall,
}

/// The moves of the menus, by their places.
pub(super) const MOVES: [How; 4] = [How::Buy, How::Loan, How::Recall, How::Release];

/// What was asked for: what is not said is the game's to decide.
#[derive(Clone, Debug)]
pub(super) struct Terms {
    how: How,
    /// Pounds for the club he leaves; `None`: what he is worth.
    fee: Option<i64>,
    /// Pounds a week; `None`: what he has, or what he wants from who has no contract.
    wage: Option<i64>,
    /// The day it ends, as a field of a day has it.
    until: i64,
    shirt: Option<i64>,
    /// How much of the wage the one who borrows him pays, in the hundred.
    share: i64,
    job: u32,
}

/// The jobs of the game that somebody may be taken for.
const MANAGER: u32 = 5;
const ASSISTANT: u32 = 6;
const COACH: u32 = 8;
const SCOUT: u32 = 9;
const PHYSIO: u32 = 10;
const PLAYER: u32 = 11;

unsafe fn on_loan(p: Staff) -> bool {
    exe::contract_manager_get_loan_contract(read_usize(G_CONTRACT_MANAGER), p) != 0
}

/// Whether what he has is no more than a trial: he belongs to no club.
unsafe fn on_trial(p: Staff) -> bool {
    !terms_of(p).is_null() && terms_of(p).contract_type() & 0x3f == 5
}

/// The pay of a week he has by contract; none on a trial.
unsafe fn wage_of(p: Staff) -> Option<i64> {
    (!terms_of(p).is_null() && !on_trial(p)).then(|| read_i32(terms_of(p).addr() + contract::WAGE) as i64)
}

/// The club he belongs to; null for who is free.
unsafe fn belongs_to(p: Staff) -> Club {
    if on_trial(p) { Club(0) } else { owner_of(terms_of(p)) }
}

/// Whether a move has anything to do with him now.
pub(super) unsafe fn moves(p: Staff, how: How) -> bool {
    let with_a_club = !p.club_job().is_null();
    match how {
        How::Buy | How::Free => true,
        // (who has a job besides would leave it behind: the game lends plain players alone)
        How::Loan => plays(p) && p.job_for_club() as u32 == PLAYER && with_a_club && !on_loan(p) && !belongs_to(p).is_null(),
        How::Recall => with_a_club && on_loan(p),
        // (who is there on loan has his contract with another club: that is ended first)
        How::Release => with_a_club && !on_loan(p) && !(1..=4).contains(&p.job_for_club()),
    }
}

fn other_half(c: Club) -> u32 {
    unsafe { exe::club_get_linked_b_team(c, core::ptr::null_mut(), 1) }
}

/// The club a second team or a youth team is of: the contracts of both are all the club's.
unsafe fn club_of(team: Club) -> Club {
    let mut is_first = 0;
    let other = exe::club_get_linked_b_team(team, &mut is_first, 1);
    if other != 0 && is_first == 0 { Club(other) } else { team }
}

/// Why the game could not take the move, before anything is touched.
unsafe fn refusal(p: Staff, to: Club, terms: &Terms) -> Option<&'static str> {
    if !is_editable(p) || !may_edit() {
        return Some(tr("Nobody can move now.", "Ninguém se muda agora."));
    }
    if exe::transfer_manager_is_queued_for_free_transfer(read_usize(G_TRANSFER_MANAGER), p) != 0 {
        return Some(tr("He is already leaving his club today.", "Ele já está saindo do clube hoje."));
    }
    if terms.how == How::Release && on_loan(p) {
        return Some(tr("He is on loan: end the loan first.", "Ele está emprestado: encerre antes o empréstimo."));
    }
    if matches!(terms.how, How::Release | How::Recall) {
        return (!moves(p, terms.how)).then(|| tr("There is nothing to end.", "Não há o que encerrar."));
    }
    if to.nation().is_null() {
        return Some(tr("That club cannot take anybody.", "Esse clube não pode receber ninguém.")); // (it is of no country, which the game asks for)
    }
    let owner = belongs_to(p);
    let passing = on_loan(p) || on_trial(p); // (the club he is at may still sign him)
    if exe::database_is_national_team(to) != 0 || to == p.club_job() && !passing || terms.job == PLAYER && !owner.is_null() && (to == owner || other_half(to) == owner.addr()) {
        return Some(tr("He already belongs to that club.", "Ele já é desse clube."));
    }
    if terms.how == How::Loan {
        if !moves(p, How::Loan) {
            return Some(if on_loan(p) { tr("He is already on loan.", "Ele já está emprestado.") } else { tr("Only a player with a contract can go on loan.", "Só se empresta jogador com contrato.") });
        }
        if to == p.club_job() {
            return Some(tr("He already belongs to that club.", "Ele já é desse clube."));
        }
        if exe::transfer_manager_get_future_transfer(read_usize(G_TRANSFER_MANAGER), p, 0) != 0 {
            return Some(tr("He has already signed for another club.", "Ele já acertou com outro clube."));
        }
        if read_expires(p) <= day_value(today()) {
            return Some(tr("His contract has run out: renew it first.", "O contrato dele já venceu: renove antes."));
        }
        if terms.until > read_expires(p) || terms.until <= day_value(today()) {
            return Some(tr("A loan cannot outlast his contract.", "O empréstimo termina no máximo com o contrato dele."));
        }
    }
    if terms.job == MANAGER {
        let now = to.manager();
        return if exe::club_can_be_managed(to) == 0 {
            Some(tr("That club cannot have a manager.", "Esse clube não aceita técnico."))
        } else if exe::human_manager_is_human_club(to, 1, 1, 0, 0) != 0 || !now.is_null() && id_of(now) >= read_i32(G_STAFF_COUNT) - 16 {
            Some(tr("That club is run by a human manager.", "Esse clube é de um técnico humano."))
        } else {
            None
        };
    }
    // (a second team signs by its club, which takes him first; the staff of the two is one, but for a youth team with one of its own, which
    // borrows by itself too)
    let youth = opt_club_youth::youth_of(club_of(to)) == Some(to);
    let club = if youth && terms.how == How::Loan { to } else { club_of(to) };
    let goes_on = club != to && (terms.job == PLAYER || youth);
    for club in [Some(club), goes_on.then_some(to)].into_iter().flatten() {
        if terms.job == PLAYER {
            if places_in(club, p) > 0 {
                continue; // (on trial or on loan there: the place is his already)
            }
            // the ones the game made up to fill a squad give their places back
            exe::virtual_staff_remove_virtual_players(read_usize(G_VIRTUAL_STAFF), club, 0);
            if exe::database_count_club_squad(club, 0, 0) as i8 >= 50 {
                return Some(tr("That club already has 50 players.", "Esse clube já tem 50 jogadores."));
            }
        }
        if exe::database_club_has_room_for_job(club, terms.job, p) == 0 {
            return Some(tr("That club has no vacancy for that job.", "Esse clube não tem vaga nesse cargo."));
        }
    }
    None
}

/// In how many places of the squad of a club he is.
unsafe fn places_in(club: Club, p: Staff) -> u32 {
    (0..50).filter(|k| club.squad(*k) == p.addr()).count() as u32
}

/// The day his contract ends; 0 without one.
unsafe fn read_expires(p: Staff) -> i64 {
    if terms_of(p).is_null() { 0 } else { FIELDS[field("expires") as usize].now(p) }
}

/// A day in the form the routines of the game take.
unsafe fn date_of(v: i64) -> [u32; 2] {
    let mut date = [0u32; 2];
    exe::new_date(date.as_mut_ptr() as u32, (v % 1000) as u32, (v / 1000) as u32);
    date
}

/// Everything that hangs on him goes: the bids, the contracts he was offered and what was held.
unsafe fn free_of_offers(p: Staff) {
    exe::transfer_manager_collapse_offers_for_player(read_usize(G_TRANSFER_MANAGER), p);
    exe::contract_manager_remove_pending_offers_for_staff(read_usize(G_CONTRACT_MANAGER), p);
    exe::contract_manager_remove_held_offers(read_usize(G_CONTRACT_MANAGER), id_of(p) as u32);
}

/// Does a move that was not refused; false when the game did not take it.
unsafe fn carry(p: Staff, to: Club, terms: &Terms) -> bool {
    let done = match terms.how {
        How::Release => release(p),
        How::Recall => recall(p),
        How::Loan => lend(p, to, terms),
        _ if terms.job == MANAGER => put_in_charge(p, to),
        _ => sign(p, to, terms),
    };
    write_u32(G_GAME_UNSAVED_CHANGES_FLAG, 1);
    done
}

/// The bid, the contract and the move in one, as `add_config_future_transfer` prepares it and `try_complete_offer` ends it.
unsafe fn sign(p: Staff, to: Club, terms: &Terms) -> bool {
    let (transfers, contracts, managers) = (read_usize(G_TRANSFER_MANAGER), read_usize(G_CONTRACT_MANAGER), read_usize(G_MANAGER_MANAGER));
    let (team, to) = (to, club_of(to));
    let (id, club_id, from) = (id_of(p) as u32, read_u32(to.addr()), belongs_to(p));
    let led: Vec<Club> = [p.club_job(), p.national_job()].into_iter().filter(|c| !c.is_null() && c.manager() == p).collect();
    let wage = terms.wage.or(wage_of(p));
    let fee = if terms.how == How::Free || from.is_null() { 0 } else { terms.fee.unwrap_or(p.value() as i32 as i64).clamp(0, i32::MAX as i64) };
    free_of_offers(p);
    // (a new bid of a human for somebody offers in exchange who the last one did)
    let last = Offer(exe::transfer_manager_find_club_offer_for_player(transfers, p, to, 1));
    if last.addr() != 0 && !last.exchange_players().is_null() {
        let offered: Vec<u32> = llist_items_from_start(last.exchange_players()).into_iter().map(|at| staff_at(read_i32(at) as i32).addr()).collect();
        offered.into_iter().for_each(|q| transfer_offer_remove_exchange_player(last.addr(), q));
    }
    // (who has no sheet of a player is bid for with no fee, which is written after)
    add_config_future_transfer(transfers, p.addr(), to.addr(), G_CURRENT_DATE, if plays(p) { fee as i32 } else { 0 }, wage.unwrap_or(-1) as i32, 1);
    let new = Contract(exe::contract_manager_find_contract_offer(contracts, id, club_id));
    let offer = Offer(exe::transfer_manager_find_club_offer_for_player(transfers, p, to, 0));
    if new.is_null() || offer.addr() == 0 {
        return false;
    }
    if terms.job != PLAYER {
        exe::staff_contract_set_to_desired_contract(new, p, to, offer.slot_index() as i32, 2, terms.job, 0, 0);
        // (who does not want to come asks for a wage nobody pays: the most the club gives for the job is enough)
        let most = exe::finance_get_max_staff_wage(exe::financetable_get_club_finance(read_usize(G_FINANCE_TABLE), to), terms.job as i8);
        new.set_wage(wage.map_or(new.wage().min(most.max(0)), |wage| wage as i32));
        offer.set_job_type(terms.job as u8);
        write_u8(new.addr() + contract_offer::JOB, terms.job as u8);
        if p.non_player().is_null() {
            let spare = |at: u32| (new.addr() + at) as *mut u32;
            take_spare_non_player_record(read_usize(G_PLAYER_REGEN), spare(contract_offer::RESERVED_RECORD), spare(contract_offer::RESERVED_RECORD_ARG1), spare(contract_offer::RESERVED_RECORD_ARG2));
        }
    }
    let end = date_of(terms.until);
    transfer_manager_assign_date(new.addr() + contract::CONTRACT_EXPIRES, end.as_ptr() as u32);
    new.set_contract_type((new.contract_type() & 0xc0) | 2);
    write_i32(new.addr() + contract::UNKNOWN, 0); // (what he is paid for signing)
    offer.set_fee(fee as u32);
    offer.set_appearance_fee(0);
    offer.set_international_fee(0);
    offer.set_sell_on_percent(0);
    offer.set_instalments(0);
    exe::transfer_manager_remove_future_transfer(transfers, offer);
    exe::transfer_manager_detach_offer_players(transfers, offer);
    exe::contract_manager_remove_held_offers(contracts, id);
    exe::transfer_manager_post_transfer_completed_news(transfers, offer);
    exe::transfer_manager_finalise_transfer(transfers, offer);
    if p.club_job() != to {
        return false;
    }
    if !terms_of(p).is_null() {
        p.set_wage(read_i32(terms_of(p).addr() + contract::WAGE) as u32);
    }
    if team != to {
        opt_club_youth::go_down(p, to, team);
    }
    if terms.job == PLAYER {
        number(p, p.club_job(), terms.shirt);
    }
    for club in [from, to].into_iter().filter(|c| !c.is_null()) {
        update_club_wage_bill(club.addr());
    }
    not_for_another(p);
    // who had him for a manager looks for another
    for club in led.into_iter().filter(|c| c.manager().is_null() && exe::club_can_be_managed(*c) != 0) {
        exe::manager_manager_add_job_vacancy(managers, club, p);
    }
    true
}

/// What is in a list of the managers.
unsafe fn waiting_in(list: u32) -> Vec<u32> {
    if list == 0 { Vec::new() } else { llist_items_from_start(Llist(list)) }
}

/// Who had been chosen for the vacancy of a manager has another club now: that one looks for somebody else.
unsafe fn not_for_another(p: Staff) {
    let managers = read_usize(G_MANAGER_MANAGER);
    let list = read_usize(managers + manager_manager_fields::VACANCY_LIST);
    for item in waiting_in(list).into_iter().filter(|item| read_i32(*item + VACANCY_CHOSEN) == id_of(p)) {
        let club = VacancyItem(item).club();
        clear_job_application_date(managers, club);
        exe::llist_remove(list, item);
        if club.manager().is_null() {
            exe::manager_manager_add_job_vacancy(managers, club, p);
        }
    }
}

/// His shirt at the new club: the one that was asked for, whose owner takes another, or a free one.
unsafe fn number(p: Staff, club: Club, shirt: Option<i64>) {
    let squads = read_usize(G_SQUAD_MANAGER);
    if exe::squad_manager_club_uses_squad_numbers(squads, club, 0) == 0 {
        return;
    }
    exe::squad_manager_allocate_squad_number(squads, club, p);
    if let Some(n) = shirt {
        let mut draft = Vec::new();
        change(&mut draft, id_of(p), field("number"), n);
        write(&draft);
    }
}

/// A loan from today, as `add_config_loan` makes one, with the wage shared out and what a loan that was negotiated leaves behind.
unsafe fn lend(p: Staff, to: Club, terms: &Terms) -> bool {
    let (transfers, contracts) = (read_usize(G_TRANSFER_MANAGER), read_usize(G_CONTRACT_MANAGER));
    let owner = owner_of(terms_of(p));
    free_of_offers(p);
    let (mut from, mut until) = (date_of(day_value(today())), date_of(terms.until));
    add_config_loan(transfers, p.addr(), to.addr(), from.as_mut_ptr() as u32, until.as_mut_ptr() as u32);
    let loan = Contract(exe::contract_manager_get_loan_contract(contracts, p));
    if loan.is_null() {
        return false;
    }
    loan.set_wage((read_i32(terms_of(p).addr() + contract::WAGE) as i64 * terms.share / 100) as i32);
    let at = p.club_job();
    exe::staff_records_add_loan_records(read_usize(G_STAFF_RECORDS), p, owner, at);
    past_transfer_of(p, owner, at, 2);
    number(p, at, terms.shirt);
    exe::shortlist_manager_suspend_clubs_shortlisting_player(read_usize(transfers + transfer_manager_fields::SHORTLIST_MANAGER), p, 1);
    exe::awol_clear_awol(read_usize(G_AWOL), p);
    [owner, at].into_iter().for_each(|club| update_club_wage_bill(club.addr()));
    true
}

/// A line in the transfers of the season (`record_manager_move` has the other of ours): 2 for a loan.
unsafe fn past_transfer_of(p: Staff, from: Club, to: Club, kind: u8) {
    let mut record = [0u8; 0x28];
    let at = record.as_mut_ptr() as u32;
    exe::date_date_54a110(at + past_transfer::DATE);
    write_i32(at, id_of(p));
    for (k, name) in [p.first_name(), p.second_name(), p.common_name()].into_iter().enumerate() {
        write_i32(at + past_transfer::FIRST_NAME_ID + ((4 * k) as u32), if name == 0 { -1 } else { read_i32(name + names::ID) });
    }
    write_i32(at + past_transfer::TO_CLUB_ID, read_i32(to.addr()));
    write_i32(at + past_transfer::FROM_CLUB_ID, read_i32(from.addr()));
    write_u8(at + past_transfer::MOVE_TYPE, kind);
    transfer_manager_assign_date(at + past_transfer::DATE, G_CURRENT_DATE);
    exe::transfer_manager_add_past_transfer(read_usize(G_TRANSFER_MANAGER), record.as_mut_ptr());
}

/// The loan ends today, with its news.
unsafe fn recall(p: Staff) -> bool {
    let contracts = read_usize(G_CONTRACT_MANAGER);
    exe::contract_manager_post_contract_end_news(contracts, p, 6, 0);
    end_loan(contracts, p.addr());
    !on_loan(p)
}

/// The club lets him go and pays nothing: a manager is dismissed, and the club looks for another.
unsafe fn release(p: Staff) -> bool {
    let (transfers, contracts) = (read_usize(G_TRANSFER_MANAGER), read_usize(G_CONTRACT_MANAGER));
    let (job, club, terms) = (p.job_for_club() as u32, p.club_job(), terms_of(p));
    if club.manager() == p {
        let managers = read_usize(G_MANAGER_MANAGER);
        exe::manager_manager_remove_club_manager(managers, club, 1, 0, 0);
        if exe::club_can_be_managed(club) != 0 {
            exe::manager_manager_add_job_vacancy(managers, club, p);
        }
        return p.club_job().is_null();
    }
    if on_trial(p) {
        // the trial ends as on its last day
        exe::transfer_manager_collapse_offers_for_player(transfers, p);
        contract_day_end(contracts, terms.addr() + contract::CONTRACT_EXPIRES, p, terms);
        return p.club_job().is_null();
    }
    if plays(p) && !terms.is_null() {
        let owner = owner_of(terms);
        exe::staff_records_add_free_release_records(read_usize(G_STAFF_RECORDS), p);
        exe::transfer_manager_cancel_offers_for_released_player(transfers, p);
        exe::contract_manager_remove_pending_offers_for_staff(contracts, p);
        exe::transfer_manager_free_transfer_staff(transfers, p, owner, 1, 0, 0);
    } else {
        // as the game ends the contract of who works without playing (contract_screens.cpp)
        if !terms.is_null() {
            exe::transfer_manager_cancel_offers_for_released_player(transfers, p);
            exe::contract_manager_remove_pending_offers_for_staff(contracts, p);
            exe::contract_manager_remove_contract(contracts, p);
        }
        exe::database_remove_staff_from_club(club, p, 0u32, 1, 0);
        exe::transfer_manager_free_transfer_staff(transfers, p, club, 0, 0, 1);
    }
    // (who had the club but no place in it, which happens to who does not fit, keeps it in the routines of the game)
    p.set_club_job(Club(0));
    if job != PLAYER {
        the_staff_changed(club, job);
    }
    true
}

/// The club of a human keeps lists of its scouts and of who trains whom.
unsafe fn the_staff_changed(club: Club, job: u32) {
    if exe::human_manager_is_human_club(club, 1, 1, 0, 0) != 0 && !club.manager().is_null() {
        if job == SCOUT {
            exe::scout_manager_sync_scout_lists(read_usize(G_SCOUT_MANAGER), club.manager());
        }
        exe::training_manager_update_coach_assignments(read_usize(G_TRAINING_MANAGER), club, 0);
    }
}

/// He takes a club of the computer; who had it leaves in silence.
unsafe fn put_in_charge(p: Staff, to: Club) -> bool {
    let managers = read_usize(G_MANAGER_MANAGER);
    if p.non_player().is_null() || on_loan(p) && !recall(p) {
        return false;
    }
    free_of_offers(p);
    let (job, club) = (p.job_for_club() as u32, p.club_job());
    if matches!(job, 3 | 4 | 7) && !club.is_null() {
        exe::database_remove_staff_from_club(club, p, 0u32, 1, 0); // (the game leaves these in the place they had)
    }
    // (what the board had decided about the one who was there is not for him)
    for (list, id) in [(manager_manager_fields::DEPARTURE_LIST, 2), (manager_manager_fields::ULTIMATUM_LIST, 0)].map(|(at, id)| (read_usize(managers + at), id)) {
        waiting_in(list).into_iter().filter(|item| read_i32(*item + id) == read_i32(to.addr())).for_each(|item| _ = exe::llist_remove(list, item));
    }
    if !to.manager().is_null() {
        exe::manager_manager_remove_club_manager(managers, to, 3, 0, 0);
    }
    exe::manager_manager_appoint_manager_to_club(managers, to, p);
    exe::contract_manager_remove_contract(read_usize(G_CONTRACT_MANAGER), p); // (a manager has none)
    not_for_another(p);
    if !club.is_null() {
        the_staff_changed(club, job);
    }
    to.manager() == p
}

/// Moves everybody who may be moved. Those who may not, with the reason.
unsafe fn move_them(people: &[i32], to: Club, terms: &Terms) -> Vec<(i32, &'static str)> {
    let mut left = Vec::new();
    let batch = next_batch();
    for id in people {
        let p = staff_at(*id as i32);
        let from = if on_trial(p) { Club(0) } else { p.club_job() };
        if let Some(why) = refusal(p, to, terms) {
            left.push((*id, why));
            continue;
        }
        let (club, days, at) = (club_called, day_words(terms.until), p.club_job());
        let paid = terms.how == How::Buy && terms.job != MANAGER && !belongs_to(p).is_null();
        let price = if paid { sum(terms.fee.unwrap_or(p.value() as i32 as i64)) } else { tr("for free", "sem custo").to_string() };
        if !carry(p, to, terms) {
            left.push((*id, tr("The game did not accept it.", "O jogo não aceitou.")));
            continue;
        }
        let to = if p.club_job().is_null() { to } else { p.club_job() };
        let said = match terms.how {
            How::Buy | How::Free if from.is_null() => format!("{} {}", tr("He had no club and went to", "Sem clube, foi para"), club(to)),
            How::Buy | How::Free => format!("{} {} {} {}, {price}", tr("From", "De"), club(from), tr("to", "para"), club(to)),
            How::Loan => format!("{} {} {} {days}", tr("On loan to", "Empréstimo para"), club(to), tr("until", "até")),
            How::Recall => format!("{} {}", tr("End of the loan:", "Fim do empréstimo:"), club(from)),
            How::Release => format!("{} {}", tr("Contract ended:", "Contrato rescindido:"), club(at)),
        };
        write_the_entry(batch, *id, called(p), Json::Null, vec![said], Vec::new(), Vec::new());
        // what waited to be confirmed of his contract was of the one that ended
        with_session(|s| {
            let ended = |who: i32, k: u32| who == *id && FIELDS[k as usize].of_the_contract();
            s.draft.retain(|c| !ended(c.who, c.field) && c.because.is_none_or(|b| !ended(b.who, b.field)));
            s.deeds.retain(|d| d.0 != *id || !matches!(d.1, Deed::Reserves | Deed::FirstTeam));
            s.marked.retain(|who| who != id);
            s.order = Default::default();
        });
    }
    left
}

fn day_words(v: i64) -> String {
    let (d, m, y) = day_of(v).date();
    format!("{d}.{m}.{y}")
}

// The box.

/// What the box asks, in the order the keys go.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Slot {
    Sought,
    Fee,
    Wage,
    Until,
    Shirt,
    Share,
}

#[derive(Clone, Debug)]
struct Form {
    people: Vec<i32>,
    /// Who comes is looked for, and the club is this one; without it the club is looked for.
    brings: Option<i32>,
    terms: Terms,
    sought: String,
    /// The clubs or the people found, and the one that was chosen.
    found: Vec<i32>,
    chosen: Option<i32>,
    typing: Option<Slot>,
    /// What the slot held when it began to be typed: what is left as it was is no answer.
    before: String,
    /// The day was typed: it is no more the one that goes with the move.
    dated: bool,
    said: String,
}

static FORM: Mutex<Option<Form>> = Mutex::new(None);

fn form() -> Option<Form> {
    FORM.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

fn with_form(f: impl FnOnce(&mut Form)) {
    if let Some(form) = FORM.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        f(form);
    }
}

/// The ids of its items.
const KIND: u32 = 0x6d0; // for a price, for nothing, on loan
const TYPED: u32 = 0x6d1;
const SLOT: u32 = 0x6d2;
const FOUND: u32 = 0x6d3;
const WORK: u32 = 0x6d4;
const CANCEL: u32 = 0x6d5;
const CONFIRM: u32 = 0x6d6;

static LETTERS: [AtomicU8; 0x40] = [const { AtomicU8::new(0) }; 0x40];
const LONGEST: i32 = 40;
/// How many of those found are shown.
const SHOWN: u32 = 5;

fn rgb(r: u32, g: u32, b: u32) -> u32 {
    unsafe { exe::graphics_rgb_to_pixel(r, g, b, 0) as u32 }
}

fn write_letters(words: &str) {
    let letters = bytes(words);
    LETTERS.iter().enumerate().for_each(|(k, b)| b.store(letters.get(k).copied().filter(|_| k < (LONGEST as u32 as usize)).unwrap_or(0), Relaxed));
}

fn letters() -> String {
    unsafe { from_game(LETTERS.as_ptr() as u32) }
}

/// The day a move ends when nobody says another: three seasons from now, or a loan at the end of this one, or with his contract before it.
unsafe fn day_for(how: How, people: &[i32]) -> i64 {
    let season = |years: i32| day_value(Day::new(30, 6, today().year() + years + (today() >= Day::new(1, 5, today().year())) as i32));
    match how {
        How::Loan => people.iter().map(|id| read_expires(staff_at(*id as i32))).filter(|end| *end > day_value(today())).fold(season(0), i64::min),
        _ => season(2),
    }
}

/// Somebody else was chosen, or another way to move: what was not typed for it is worked out again.
unsafe fn for_another(f: &mut Form) {
    if !f.dated {
        f.terms.until = day_for(f.terms.how, &f.people);
    }
}

/// One of those found is chosen. The price and the pay are of each person.
unsafe fn choose(f: &mut Form, chosen: Option<i32>) {
    if f.chosen != chosen && f.brings.is_some() {
        (f.terms.fee, f.terms.wage) = (None, None);
    }
    f.chosen = chosen;
    if f.brings.is_some() {
        f.people = f.chosen.into_iter().collect();
        for_another(f);
    }
}

/// Opens the box for some people, or for who is to come to a club.
pub(super) unsafe fn open(people: Vec<i32>, brings: Option<Club>, how: How) {
    if exe::screenmanager_open_screen(SCREEN_MANAGER, build as *const () as u32, answer as *const () as u32, 1, 0u32, 0) == 0 {
        return;
    }
    let first = people.first().map(|id| staff_at(*id as i32));
    let until = day_for(how, &people);
    let job = first.map_or(PLAYER, |p| if plays(p) { PLAYER } else { match p.job_for_club() as u32 { job @ (MANAGER | ASSISTANT | COACH | SCOUT | PHYSIO) => job, 7 => ASSISTANT, _ => COACH } });
    let terms = Terms { how, fee: None, wage: None, until, shirt: None, share: 100, job };
    let asks = !matches!(how, How::Release | How::Recall);
    write_letters("");
    *FORM.lock().unwrap_or_else(|e| e.into_inner()) = Some(Form { people, brings: brings.map(|c| read_i32(c.addr())), terms, sought: String::new(), found: Vec::new(), chosen: None, typing: asks.then_some(Slot::Sought), before: String::new(), dated: false, said: String::new() });
}

/// The slots a move has, in order.
fn slots(f: &Form) -> Vec<Slot> {
    let several = f.people.len() > 1;
    match f.terms.how {
        _ if f.terms.job == MANAGER => vec![Slot::Sought],
        How::Release | How::Recall => Vec::new(),
        How::Loan => vec![Slot::Sought, Slot::Until, Slot::Share],
        how => [Some(Slot::Sought), (how == How::Buy).then_some(Slot::Fee), Some(Slot::Wage), Some(Slot::Until), (f.terms.job == PLAYER && !several).then_some(Slot::Shirt)].into_iter().flatten().collect(),
    }
}

unsafe fn slot_name(slot: Slot, f: &Form) -> &'static str {
    match slot {
        Slot::Sought if f.brings.is_some() => tr("Player", "Jogador"),
        Slot::Sought => tr("Club", "Clube"),
        Slot::Fee if f.people.len() > 1 => tr("Fee for each", "Valor de cada um"),
        Slot::Fee => tr("Fee", "Valor pago"),
        Slot::Wage => tr("Wages", "Salário"),
        Slot::Until if f.terms.how == How::Loan => tr("Until", "Até"),
        Slot::Until => tr("Contract until", "Contrato até"),
        Slot::Shirt => tr("Shirt", "Camisa"),
        Slot::Share => tr("Share of wages", "Parte do salário"),
    }
}

/// What a slot shows: what was typed, or what it is when nothing is.
unsafe fn slot_words(slot: Slot, f: &Form) -> String {
    let alone = || f.people.first().filter(|_| f.people.len() == 1).map(|id| staff_at(*id as i32));
    match slot {
        Slot::Sought => match (f.chosen, f.brings) {
            (Some(id), None) => from_game(club_at(id as i32).addr() + club::NAME),
            (Some(id), Some(_)) => called(staff_at(id as i32)),
            _ => f.sought.clone(),
        },
        Slot::Fee => match amount_of(slot, f) {
            Some(v) => sum(v),
            None => tr("what each is worth", "o que cada um vale").to_string(),
        },
        Slot::Wage => match (amount_of(slot, f), alone()) {
            (Some(v), _) => sum(v * weeks()),
            (None, Some(_)) => tr("what he asks for", "o que ele pedir").to_string(),
            _ => tr("the same as now", "o de hoje").to_string(),
        },
        Slot::Until => day_words(f.terms.until),
        Slot::Shirt => f.terms.shirt.map_or(tr("a free one", "uma livre").to_string(), |n| n.to_string()),
        Slot::Share => format!("{}%", f.terms.share),
    }
}

/// The price or the pay that was asked for, or what it is for one person when nothing was.
unsafe fn amount_of(slot: Slot, f: &Form) -> Option<i64> {
    let alone = f.people.first().filter(|_| f.people.len() == 1).map(|id| staff_at(*id as i32));
    match slot {
        Slot::Fee => f.terms.fee.or(alone.map(|p| if belongs_to(p).is_null() { 0 } else { p.value() as i32 as i64 })),
        _ => f.terms.wage.or(alone.and_then(|p| wage_of(p))),
    }
}

unsafe fn slot_help(slot: Slot, f: &Form) -> String {
    match slot {
        Slot::Sought if f.brings.is_some() => tr("Type three letters of the name", "Digite três letras do nome").to_string(),
        Slot::Sought => tr("Type part of the name", "Digite parte do nome").to_string(),
        Slot::Fee => FIELDS[field("release_fee") as usize].takes(),
        Slot::Wage => FIELDS[field("wage") as usize].takes(),
        Slot::Until => tr("day.month.year", "dia.mês.ano").to_string(),
        Slot::Shirt => tr("from 1 to 50", "de 1 a 50").to_string(),
        Slot::Share => tr("paid by the club that borrows him", "quanto paga o clube que recebe").to_string(),
    }
}

/// What was typed in a slot goes to the form; what is wrong with it.
unsafe fn take(slot: Slot) -> Result<(), String> {
    let words = letters();
    if slot != Slot::Sought && form().is_some_and(|f| f.before == words) {
        return Ok(());
    }
    let empty = matches!(words.trim(), "" | "-");
    let money = |words: &str| amount_in(words).map(|n| pounds(n)).ok_or_else(|| tr("Type an amount.", "Digite um valor.").to_string());
    match slot {
        Slot::Sought => {}
        Slot::Fee if empty => with_form(|f| f.terms.fee = None),
        Slot::Fee => {
            let v = money(&words)?;
            with_form(|f| f.terms.fee = Some(v.clamp(0, 2_000_000_000)));
        }
        Slot::Wage if empty => with_form(|f| f.terms.wage = None),
        Slot::Wage => {
            let v = money(&words)? / weeks();
            with_form(|f| f.terms.wage = Some(v.clamp(1, MOST_WAGE)));
        }
        Slot::Until => {
            let day = day_in(&words, false, today()).ok_or_else(|| tr("Type the day, the month and the year, as in 30.6.29.", "Digite dia, mês e ano, como em 30.6.29.").to_string())?;
            if !(1..366 * 15).contains(&(day - today())) {
                return Err(tr("It must end after today and within 15 years.", "Termina depois de hoje e em até 15 anos.").to_string());
            }
            with_form(|f| (f.terms.until, f.dated) = (day_value(day), true));
        }
        Slot::Shirt | Slot::Share => {
            let n = if empty { None } else { Some(amount_in(&words).ok_or_else(|| tr("Type a number.", "Digite um número.").to_string())?) };
            with_form(|f| if slot == Slot::Shirt { f.terms.shirt = n.map(|n| n.clamp(1, 50)) } else { f.terms.share = n.unwrap_or(100).clamp(0, 100) });
        }
    }
    Ok(())
}

/// The letters that were there when they were looked at last, and since when: they are looked for once nobody types. (To go through everybody
/// takes longer than from a letter to the next, and the game keeps one of those that come meanwhile.)
static SEEN: Mutex<(String, u32)> = Mutex::new((String::new(), 0));
const PAUSE: u32 = 250;

/// Looks for what was typed so far, when it is another thing than before; true when there is something new to show. `now`: without a pause.
unsafe fn look(now: bool) -> bool {
    let words = letters();
    let Some(f) = form().filter(|f| f.typing == Some(Slot::Sought) && f.sought != words) else { return false };
    let time = exe::utils_get_time_ms();
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if seen.0 != words {
        *seen = (words.clone(), time);
    }
    if !now && time.wrapping_sub(seen.1) < PAUSE {
        return false;
    }
    let found: Vec<i32> = match f.brings {
        Some(club) if words.trim().chars().count() >= 3 => {
            let club = club_at(club as i32);
            people_named(&words, |p| plays(p) && is_editable(p) && (p.club_job() != club || on_loan(p) || on_trial(p))).into_iter().take(SHOWN as usize).map(|p| id_of(p)).collect()
        }
        Some(_) => Vec::new(),
        None => clubs_named(&words).into_iter().filter(|c| !c.nation().is_null()).take(SHOWN as usize).map(|c| read_i32(c.addr())).collect(),
    };
    with_form(|f| {
        choose(f, found.first().copied());
        (f.sought, f.found) = (words, found);
        f.said.clear();
    });
    true
}

unsafe extern "C" fn build() {
    let Some(f) = form() else { return };
    let (pale, yellow, green, grey, orange) = (job_colour(G_GUI_COLOUR_PALE_GREY), job_colour(G_GUI_COLOUR_YELLOW), rgb(0x60, 0xe8, 0x60), job_colour(G_GUI_COLOUR_GREY), rgb(255, 150, 40));
    let panel = rgb(0, 0x38, 0);
    let how = f.terms.how;
    let asks = !matches!(how, How::Release | How::Recall);
    exe::background_set_picture(0);
    tel26_add_area(current_human_display(), [0, 0, 0x31f, 0x257, 1, 0, 1, 0, 2, 0, u32::MAX]);
    let [x1, y1, x2, y2] = if asks { [0xa4, 0x46, 0x2da, 0x20a] } else { [0xc8, 0xa8, 0x2b4, 0x18a] };
    text([x1, y1, x2, y2], BUTTON, panel, AT_LEFT, 1, pale, "");
    let who = match (f.people.len(), f.brings) {
        (_, Some(club)) => club_called(club_at(club as i32)),
        (1, _) => called(staff_at(f.people[0] as i32)),
        (n, _) => format!("{n} {}", tr("players", "jogadores")),
    };
    let title = match how {
        _ if f.brings.is_some() => format!("{}: {who}", tr("Bring a player", "Trazer jogador")),
        How::Release => format!("{}: {who}", tr("Release", "Rescindir o contrato")),
        How::Recall => format!("{}: {who}", tr("End the loan", "Encerrar o empréstimo")),
        How::Loan => format!("{}: {who}", tr("Loan out", "Emprestar")),
        _ => format!("{}: {who}", tr("Move to another club", "Mudar de clube")),
    };
    let at = [x1 + 0xa, y1 + 8, x2 - 0xa, y1 + 0x2c];
    text(at, BUTTON, 0, CENTRE, font_for(&title, at, 1, 4), pale, &title);
    let mut y = y1 + 0x36;
    let (left, wide) = (x1 + 0xa2, 0x96);
    let mut typed = None;
    if asks {
        let one = f.people.first().map(|id| staff_at(*id as i32));
        let works = one.is_some_and(|p| !plays(p));
        // how, or for what job
        let choice = |x: i32, y: i32, wide: i32, words: &str, on: bool, id: u32, value: u32| {
            let at = [x, y, x + wide - 4, y + 0x14];
            button(at, if on { FRAMED } else { BUTTON }, if on { rgb(0, 0x4c, 0) } else { panel }, font_for(words, at, 1, 2), if on { yellow } else { green }, words, id, value);
        };
        let label = |y: i32, words: &str| {
            let at = [x1 + 0x12, y, left - 6, y + 0x14];
            text(at, BARE, 0, AT_LEFT, font_for(words, at, 1, 3), pale, words);
        };
        label(y, tr("How", "Como"));
        let kinds = [(How::Buy, tr("Transfer", "Transferência"), true), (How::Loan, tr("Loan", "Empréstimo"), !works), (How::Free, tr("Free", "Sem custo"), true)];
        for (n, (kind, words, _)) in kinds.into_iter().filter(|k| k.2).enumerate() {
            choice(left + 0x80 * n as i32, y, 0x80, words, kind == how, KIND, kind as u32);
        }
        y += 0x1a;
        if works {
            label(y, tr("Job", "Cargo"));
            // (in the words of the game, which his screen has too)
            let (at, words) = ([left, y, left + 0x100, y + 0x14], job_called(f.terms.job));
            let menu = menu_of(button(at, BUTTON, grey, font_for(&words, at, 1, 2), pale, &words, 0, 0), true);
            [MANAGER, ASSISTANT, COACH, SCOUT, PHYSIO].into_iter().for_each(|job| _ = entry(menu, &job_called(job), job == f.terms.job, WORK, job));
            y += 0x1a;
        }
        for slot in slots(&f) {
            label(y, slot_name(slot, &f));
            let at = [left, y, if slot == Slot::Sought { x2 - 0x12 } else { left + wide }, y + 0x14];
            if f.typing == Some(slot) {
                // (what is looked for grows with each letter; in the others the first one takes the place of what is there)
                let most = if slot == Slot::Sought { LONGEST } else { -LONGEST };
                write_u32(DISPLAY_KEY_CODE, 0);
                typed = Some(Place::On(at).item(0x80038, FILLED | 0x800, rgb(0, 0, 160), if slot == Slot::Sought { AT_LEFT } else { CENTRE }, font_for(&letters(), at, 1, 2), rgb(255, 255, 255), LETTERS.as_ptr() as u32, most, TYPED, 0));
            } else {
                let words = slot_words(slot, &f);
                Place::On(at).item(2, FILLED | 0x800, rgb(0, 0, 60), if slot == Slot::Sought { AT_LEFT } else { CENTRE }, font_for(&words, at, 1, 2), yellow, bytes(&words).as_ptr() as u32, 0, SLOT, slot as u32);
            }
            if slot != Slot::Sought {
                let (at, words) = ([left + wide + 8, y, x2 - 8, y + 0x14], slot_help(slot, &f));
                text(at, BARE, 0, AT_LEFT, font_for(&words, at, 1, 1), green, &words);
            }
            y += 0x17;
            if slot == Slot::Sought {
                for (n, id) in f.found.iter().enumerate() {
                    found_line(&f, *id, n as u32, [left, y, x2 - 0x12, y + 0x13]);
                    y += 0x13;
                }
                if f.found.is_empty() {
                    let at = [left, y, x2 - 0x12, y + 0x13];
                    let few = f.sought.trim().chars().count() < if f.brings.is_some() { 3 } else { 1 };
                    let words = if few { slot_help(slot, &f) } else { tr("Nothing found so far.", "Nada encontrado até aqui.").to_string() };
                    text(at, BARE, 0, AT_LEFT, font_for(&words, at, 1, 1), green, &words);
                    y += 0x13;
                }
                y += 6;
            }
        }
    } else {
        for id in f.people.iter().take(4) {
            let p = staff_at(*id as i32);
            let (at, words) = ([x1 + 0x12, y, x2 - 0x12, y + 0x14], format!("{}, {}", called(p), if p.club_job().is_null() { String::new() } else { club_called(p.club_job()) }));
            text(at, BARE, 0, AT_LEFT, font_for(&words, at, 1, 2), yellow, &words);
            y += 0x15;
        }
        if f.people.len() > 4 {
            let (at, words) = ([x1 + 0x12, y, x2 - 0x12, y + 0x14], format!("{} {}{}", tr("and", "e mais"), f.people.len() - 4, tr(" more", "")));
            text(at, BARE, 0, AT_LEFT, 1, pale, &words);
        }
    }
    typing(typed);
    let what = match how {
        How::Release if f.people.len() > 1 => tr("They leave the club today and nobody is paid.", "Eles saem do clube hoje e ninguém paga nada."),
        How::Release => tr("He leaves the club today and nobody is paid.", "Ele sai do clube hoje e ninguém paga nada."),
        How::Recall => tr("He goes back today to the club he belongs to.", "Ele volta hoje para o clube dono do contrato."),
        _ => tr("The game does the whole move, money and news included. Nobody is asked.", "O jogo faz a mudança inteira, com dinheiro e notícia. Ninguém é consultado."),
    };
    let lines = if f.said.is_empty() { [(what.to_string(), pale), (tr("This cannot be undone.", "Esta ação não tem Desfazer.").to_string(), orange)] } else { [(f.said.clone(), rgb(255, 120, 60)), (String::new(), pale)] };
    for (n, (words, ink)) in lines.into_iter().enumerate() {
        let at = [x1 + 0x12, y2 - 0x58 + 0x14 * n as i32, x2 - 8, y2 - 0x46 + 0x14 * n as i32];
        text(at, BARE, 0, AT_LEFT, font_for(&words, at, 1, 1), ink, &words);
    }
    let middle = (x1 + x2) / 2 + 0x46;
    button([x1 + 0xa, y2 - 0x2a, middle - 3, y2 - 0xa], BUTTON, grey, 3, pale, tr("Cancel", "Cancelar"), CANCEL, 0);
    button([middle + 3, y2 - 0x2a, x2 - 0xa, y2 - 0xa], BUTTON, rgb(0, 100, 0), 3, yellow, tr("Confirm", "Confirmar"), CONFIRM, 0);
}

/// The game's name for a job.
unsafe fn job_called(job: u32) -> String {
    from_game(exe::database_get_job_name(job, 0, 1, core::ptr::null_mut())).trim().to_string()
}

/// A club or somebody that was found, and where he or it is.
unsafe fn found_line(f: &Form, id: i32, n: u32, at: [i32; 4]) {
    let (name, beside) = if f.brings.is_some() {
        let p = staff_at(id as i32);
        (called(p), if p.club_job().is_null() { tr("no club", "sem clube").to_string() } else { club_called(p.club_job()) })
    } else {
        let c = club_at(id as i32);
        (from_game(c.addr() + club::NAME), if c.nation().is_null() { String::new() } else { from_game(c.nation().addr() + nation::SHORT_NAME) })
    };
    let on = f.chosen == Some(id);
    let (ink, middle) = (if on { job_colour(G_GUI_COLOUR_YELLOW) } else { job_colour(G_GUI_COLOUR_PALE_GREY) }, at[2] - 0x96);
    button(at, FILLED, if on { rgb(0, 0, 130) } else { rgb(0, 0x2c, 0) }, 1, ink, "", FOUND, n as u32);
    for (at, words, align, ink) in [([at[0] + 6, at[1], middle, at[3]], name, AT_LEFT, ink), ([middle, at[1], at[2] - 6, at[3]], beside, 0x40, rgb(120, 230, 230))] {
        text(at, BARE, 0, align, font_for(&words, at, 1, 2), ink, &words);
    }
}

/// To the slot after one, or before it; the last one leads nowhere.
unsafe fn next(from: Slot, key: u32) {
    let Some(f) = form() else { return };
    let all = slots(&f);
    let at = all.iter().position(|slot| *slot == from);
    let to = match key {
        0x1b => None,
        0x26 => at.and_then(|k| k.checked_sub(1)),
        _ => at.map(|k| k + 1),
    };
    start(to.and_then(|k| all.get(k)).copied());
}

/// A slot begins to be typed, with what it holds.
unsafe fn start(slot: Option<Slot>) {
    let Some(f) = form() else { return };
    let words = match slot {
        Some(Slot::Sought) => f.sought.clone(),
        Some(Slot::Until) => day_words(f.terms.until),
        Some(Slot::Shirt) => f.terms.shirt.map_or(String::new(), |n| n.to_string()),
        Some(Slot::Share) => f.terms.share.to_string(),
        Some(slot @ Slot::Fee) => amount_of(slot, &f).map_or(String::new(), |v| in_the_currency(v).to_string()),
        Some(slot @ Slot::Wage) => amount_of(slot, &f).map_or(String::new(), |v| in_the_currency(v * weeks()).to_string()),
        None => String::new(),
    };
    write_letters(&words);
    with_form(|f| (f.typing, f.before) = (slot, letters()));
}

unsafe extern "C" fn answer(item: u32) -> i32 {
    let ended = ended();
    let Some(f) = form() else { return -9 };
    if ended != 0 {
        typing(None);
        if let Some(slot) = f.typing {
            look(true);
            match if ended == 0x1b { Ok(()) } else { take(slot) } {
                Ok(()) => {
                    with_form(|f| f.said.clear());
                    next(slot, ended);
                }
                Err(why) => with_form(|f| f.said = why),
            }
        }
        return -11;
    }
    let id = tel26_item_id(item as i16) as u32;
    if id == 0 {
        // each look with nothing clicked: what is typed is looked for as it grows
        if left_alone() {
            look(true);
            typing(None);
            with_form(|f| f.typing = None);
            return -11;
        }
        open_the_list();
        return if look(false) { -11 } else { 0 };
    }
    if id == TYPED {
        return match under_the_mouse().filter(|other| *other != item as i16) {
            Some(other) => answer(other as u16 as u32),
            None => -11,
        };
    }
    if let Some(slot) = f.typing {
        look(true);
        if id != CANCEL {
            if let Err(why) = take(slot) {
                with_form(|f| f.said = why);
                write_u32(G_MOUSE_LEFT_BUTTON_DOWN, 0);
                return -11;
            }
        }
    }
    typing(None);
    write_u32(G_MOUSE_LEFT_BUTTON_DOWN, 0);
    let value = tel26_item_value(item as i16) as u32;
    with_form(|f| f.said.clear());
    match id {
        KIND => {
            let how = [How::Buy, How::Free, How::Loan].into_iter().find(|how| *how as u32 == value).unwrap_or(How::Buy);
            with_form(|f| {
                f.terms.how = how;
                f.typing = f.typing.filter(|slot| *slot == Slot::Sought);
                for_another(f);
            });
        }
        WORK => with_form(|f| (f.terms.job, f.typing) = (value, f.typing.filter(|slot| *slot == Slot::Sought))),
        SLOT => {
            let slot = [Slot::Sought, Slot::Fee, Slot::Wage, Slot::Until, Slot::Shirt, Slot::Share].into_iter().find(|slot| *slot as u32 == value);
            start(slot);
        }
        FOUND => {
            with_form(|f| choose(f, f.found.get(value as u32 as usize).copied()));
            next(Slot::Sought, 9);
        }
        CANCEL => {
            *FORM.lock().unwrap_or_else(|e| e.into_inner()) = None;
            return -9;
        }
        CONFIRM => return confirm(),
        _ => return 0,
    }
    -11
}

unsafe fn confirm() -> i32 {
    let Some(f) = form() else { return -9 };
    let asks = !matches!(f.terms.how, How::Release | How::Recall);
    let to = f.brings.or(f.chosen).map_or(Club(0), |id| club_at(id as i32));
    if asks && (to.is_null() || f.people.is_empty()) {
        let why = if f.brings.is_some() { tr("Choose the player.", "Escolha o jogador.") } else { tr("Choose the club.", "Escolha o clube.") };
        with_form(|f| f.said = why.to_string());
        return -11;
    }
    let left = move_them(&f.people, to, &f.terms);
    if left.is_empty() {
        *FORM.lock().unwrap_or_else(|e| e.into_inner()) = None;
        return -9;
    }
    let said = match left[..] {
        [(id, why)] => format!("{}: {why}", called(staff_at(id as i32))),
        _ => format!("{} {}: {}", left.len(), tr("stayed", "ficaram"), left[0].1),
    };
    with_form(|f| {
        if f.brings.is_none() {
            f.people = left.iter().map(|(id, _)| *id).collect();
        }
        f.said = said;
    });
    -11
}

// The test of the careers.

/// Some moves of people taken at random, looked at afterwards; how many went wrong.
pub(super) unsafe fn by_itself(below: impl Fn(u32) -> u32) -> u32 {
    let mut wrong = 0;
    let anybody = || staff_at(below(read_i32(G_STAFF_COUNT) as u32 - 16) as i32);
    let any_club = || club_at(below(read_i32(G_CLUB_COUNT) as u32 - 2 * read_i32(G_NATION_COUNT) as u32) as i32);
    for _ in 0..4 {
        let (p, to) = (anybody(), any_club());
        if !is_editable(p) {
            continue;
        }
        let how = [How::Buy, How::Buy, How::Free, How::Loan, How::Release, How::Recall][below(6) as usize];
        let jobs = [MANAGER, ASSISTANT, COACH, SCOUT, PHYSIO];
        let year = today().year() as i64 + 1 + below(4) as i64;
        let until = if how == How::Loan { read_expires(p).min(year * 1000 + 180) } else { year * 1000 + 180 };
        let some = |n: u32| (below(2) == 0).then(|| below(n) as i64);
        let terms = Terms { how, fee: some(20_000_000), wage: some(50_000), until, shirt: some(50).filter(|n| *n > 0), share: below(101) as i64, job: if plays(p) { PLAYER } else { jobs[below(jobs.len() as u32) as usize] } };
        if refusal(p, to, &terms).is_some() || how == How::Loan && until <= day_value(today()) {
            continue;
        }
        // in how many squads he is, of all of them: his club's, and the one he is lent to
        let squads = || (0..read_i32(G_CLUB_COUNT) - 2 * read_i32(G_NATION_COUNT)).map(|id| places_in(club_at(id as i32), p)).sum::<u32>();
        let lost = squads() != if !plays(p) || p.club_job().is_null() { 0 } else { 1 + on_loan(p) as u32 }; // (some are in no squad of a career, and some in two)
        let (name, was) = (called(p), format!("job {}, club {}, loan {}, trial {}, in {} squads", p.job_for_club(), read_club(p.club_job()), on_loan(p), on_trial(p), squads()));
        let done = carry(p, to, &terms);
        let (at, club) = (p.club_job(), club_of(to));
        let places = if at.is_null() { 0 } else { places_in(at, p) };
        let in_all = squads();
        let right = done && match how {
            How::Release => at.is_null() && terms_of(p).is_null() && (lost || in_all == 0),
            How::Recall => !on_loan(p) && (at == owner_of(terms_of(p)) || other_half(at) == owner_of(terms_of(p)).addr()) && (lost || places == 1 && in_all == 1),
            How::Loan => on_loan(p) && places == 1 && (lost || in_all == 2),
            _ if terms.job == MANAGER => to.manager() == p,
            _ => (at == to || at == club && terms.job != PLAYER) && owner_of(terms_of(p)) == club && (lost || terms.job != PLAYER || in_all == 1) && FIELDS[field("expires") as usize].now(p) == until && terms.wage.is_none_or(|wage| read_i32(terms_of(p).addr() + contract::WAGE) as i64 == wage) && (terms.job != PLAYER || places == 1),
        };
        if !right {
            wrong += 1;
        }
        let is = if right { "right".to_string() } else { format!("WRONG ({done}; {was}; now club {}, contract with {}, places {places}, in {in_all} squads, {terms:?})", read_club(at), read_club(owner_of(terms_of(p)))) };
        linha(&format!("editor test: {:?} of {name} ({}) to {} as {}: {is}", how, id_of(p), club_called(to), terms.job));
    }
    wrong
}

unsafe fn read_club(c: Club) -> i32 {
    if c.is_null() { -1 } else { read_i32(c.addr()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn form_for(how: How, people: u32, job: u32) -> Form {
        let terms = Terms { how, fee: None, wage: None, until: 0, shirt: None, share: 100, job };
        Form { people: (0..people as i32).collect(), brings: None, terms, sought: String::new(), found: Vec::new(), chosen: None, typing: None, before: String::new(), dated: false, said: String::new() }
    }

    #[test]
    fn a_move_asks_for_what_it_needs() {
        assert_eq!(slots(&form_for(How::Buy, 1, PLAYER)), [Slot::Sought, Slot::Fee, Slot::Wage, Slot::Until, Slot::Shirt]);
        assert_eq!(slots(&form_for(How::Buy, 3, PLAYER)), [Slot::Sought, Slot::Fee, Slot::Wage, Slot::Until], "a shirt is of one alone");
        assert_eq!(slots(&form_for(How::Free, 1, COACH)), [Slot::Sought, Slot::Wage, Slot::Until]);
        assert_eq!(slots(&form_for(How::Loan, 1, PLAYER)), [Slot::Sought, Slot::Until, Slot::Share]);
        assert_eq!((slots(&form_for(How::Buy, 1, MANAGER)), slots(&form_for(How::Release, 1, PLAYER))), (vec![Slot::Sought], vec![]), "a manager has no contract");
    }
}
