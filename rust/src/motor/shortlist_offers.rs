//! A player offered to every club (`Shortlist_Manager::add_player_to_club_shortlists`), the clubs asked at once (branch
//! desempenho). With many leagues the last days of December offer thousands of players, whose contracts end, to twelve
//! thousand clubs, and one day took minutes.
//!
//! Almost every club turns him away without drawing or writing anything, so `offered_to` says so by reading only, on every
//! thread; what a club writes in its own slots on the way is told and written after, in the order of the clubs. A club that
//! draws, or that takes him, runs the whole routine in its turn, and what comes after one that took him is asked again: the
//! career is the same as with one thread (`CM_THREADS=1` walks as the original does).

use super::*;
use crate::rng::{self, Stream};

/// What a club does with the player, by the order of `try_add_player_body`.
#[derive(Clone, Copy)]
enum Offered {
    /// He is not for it. Whether it came to ask if he may be bid for (`may_bid`), which writes.
    Away { asked: bool },
    /// He is not for it, and some of its slots keep what the walk over them wrote: how many, and of each the slot, its ceiling
    /// and its target.
    Kept(u8, [(u8, i32, i32); KEPT as usize]),
    /// It draws, writes or takes him, or it may: the routine runs in order.
    InOrder,
}

/// The most slots `Offered::Kept` tells of; a club with more runs in order.
const KEPT: u32 = 4;

/// The player offered: what is the same for every club.
struct OfferedPlayer {
    this: u32,
    player: Staff,
    positions: u32,
    contract: Contract,
    /// The club of his contract, none without one.
    seller: Club,
    in_crisis: bool,
}

/// Whether asking about a person now only reads: his fitness is of today (`update_player_fitness` brings it up to date when it is
/// asked for, and an injury may end there) and no future transfer is marked (`get_future_transfer` walks the lists of offers).
pub(super) unsafe fn settled(p: Staff) -> bool {
    let id = read_i32(p.addr());
    if id < 0 || id >= read_i32(G_STAFF_COUNT) {
        return false;
    }
    let record = read_usize(read_usize(G_INJURY)).wrapping_add(id as u32 * 31);
    let transfers = TransferManagerFields(read_usize(G_TRANSFER_MANAGER));
    read_u16(record + 2) == read_u16(G_CURRENT_DATE_YEAR) && read_i16(record) == read_i16(G_CURRENT_DATE) && *staff_flags_byte(transfers, id as u32) & 0x10 == 0
}

/// Whether the table two clubs of one division are looked up in is in the order of the clubs already (`comp_stats_find_club_entry`
/// sorts it when it is not).
unsafe fn table_sorted(a: Club, b: Club) -> bool {
    if a.is_null() || b.is_null() || a.division().is_null() || a.division() != b.division() {
        return true;
    }
    let league = League(read_usize(read_usize(G_COMP_OBJECT_TABLE).wrapping_add(4 * read_u32(a.division().addr()) as u32)));
    league.is_null() || league.comp_stats() == 0 || read_u8(league.comp_stats() + comp_stats_obj::CLUB_SORT) == 0xff
}

/// Whether a human runs the club, on holiday or not: his choices are asked for in many places.
unsafe fn human(club: Club) -> bool {
    exe::human_manager_is_human_club(club, 1, 1, 0, 0) != 0 || exe::human_manager_is_human_club(club, 0, 1, 0, 0) != 0
}

impl OfferedPlayer {
    /// `None` when he is not one the clubs may be asked about at once.
    unsafe fn read(this: u32, player: Staff, positions: u32) -> Option<OfferedPlayer> {
        if !rng::rust_mode() || crate::parallel::match_workers() < 2 || crate::detours::exe_is_patched() {
            return None;
        }
        let contract = Contract(exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), player));
        let seller = if contract.is_null() { Club(0) } else { transfer_manager_club_by_id(contract.club()) };
        if !seller.is_null() && human(seller) || !player.club_job().is_null() && human(player.club_job()) {
            return None;
        }
        let finances = if seller.is_null() { 0 } else { exe::financetable_get_club_finance(read_usize(G_FINANCE_TABLE), seller) };
        Some(OfferedPlayer { this, player, positions, contract, seller, in_crisis: finances != 0 && read_u8(finances + finance::CRISIS_STATE) == 1 })
    }
}

/// `try_add_player_body` for a club no human runs, reading only (its comments say what each test is).
unsafe fn offered_to(o: &OfferedPlayer, club: Club) -> Offered {
    const AWAY: Offered = Offered::Away { asked: true };
    let (this, player, contract, seller) = (o.this, o.player, o.contract, o.seller);
    if exe::database_is_national_team(club) != 0 || seller == club && !seller.is_null() || player.club_job() == club {
        return Offered::Away { asked: false };
    }
    let manager = club.manager();
    if human(club) || !manager.is_null() && manager.non_player().is_null() {
        return Offered::InOrder;
    }
    let entry = read_usize(this + shortlist_manager_fields::CLUB_SHORTLISTS).wrapping_add((read_u32(club.addr()) as u32).wrapping_mul(9));
    if read_u8(entry + club_shortlist::ACTIVE) != 1 || read_u8(entry + club_shortlist::DAYS) >= 100 {
        return Offered::Away { asked: false };
    }
    if read_usize(this) != 0 && fill_slot_pair_listed(this, player, club) {
        return Offered::InOrder;
    }
    // the work permit (`passes_work_permit_check`) up to its grant, which draws and writes
    let (nation, target) = (player.nation(), club.nation());
    if nation.is_null() {
        return Offered::Away { asked: false };
    }
    if central_transfers::permit_needed(target, false) && nation != target && player.second_nation() != target && exe::database_is_staff_eu_national(player, target) == 0 {
        return if player.national_job().is_null() && player.int_apps() == 0 { Offered::Away { asked: false } } else { Offered::InOrder };
    }
    if club_may_bid(player, club).1 == 0 {
        return AWAY;
    }
    let cm = read_usize(G_CONTRACT_MANAGER);
    let fin = exe::financetable_get_club_finance(read_usize(G_FINANCE_TABLE), club);
    if fin == 0 {
        return AWAY;
    }
    let budget = (exe::finance_get_transfer_budget(fin, 0, 0, 0u32, 1, 0) as i32).max(0) as f64;
    let factor = max_f64(club.reputation() as i16 as f64 * read_f64(rdata::F64_0_0008), read_f64(rdata::F64_1));
    let (mut score, mut cand, mut fee) = (0i32, 0i32, 0i32);
    let (mut count, mut kept) = (0u32, [(0u8, 0i32, 0i32); KEPT as usize]);
    for i in 0..40u32 {
        let slot = read_usize(entry).wrapping_add(i * 0x25);
        let flags = read_u8(slot + shortlist_slot::FLAGS);
        if flags & 1 != 0 || read_u8(slot) != 0xb || read_i32(slot + shortlist_slot::OFFER_REF) != -1 {
            continue;
        }
        let pos = read_u16(slot + shortlist_slot::POSITION);
        if pos == 0 || pos & o.positions as u16 != pos {
            continue;
        }
        let was = (read_i32(slot + shortlist_slot::MAX_PRICE), read_i32(slot + shortlist_slot::TARGET_STAFF_ID));
        let comp = fill_slot_is_compensation_deal(this, slot, contract.addr(), club, &mut fee) != 0;
        if !contract.is_null() && !comp && club.reputation() < 7000 && player.value() as i32 as f64 > was.0 as f64 * read_f64(rdata::F64_1_3) {
            continue;
        }
        if was.1 == read_i32(slot + shortlist_slot::REPLACEMENT_STAFF_ID) && was.1 != -1 || !fill_slot_date_before(slot + shortlist_slot::DATE, G_CURRENT_DATE) {
            continue;
        }
        let st = flags & 0x1e;
        if st == 0xa {
            if player.age() as i8 > 24 {
                continue;
            }
            let job = player.club_job();
            if nation != target && (job.is_null() || job.nation() != target) {
                if player.player().current_reputation() < 1000 {
                    continue;
                }
                return Offered::InOrder; // a foreign youngster: a draw
            }
        }
        if exe::transfer_manager_player_needs_work_permit(read_usize(G_TRANSFER_MANAGER), player, club, 1) != 0 && st != 2 && st != 4 && st != 6 {
            continue;
        }
        // the slot as the walk writes it
        let mut copy = [0u8; 0x25];
        core::ptr::copy_nonoverlapping(slot as *const u8, copy.as_mut_ptr(), copy.len());
        let own = copy.as_mut_ptr() as u32;
        let valuation = read_i32(slot + shortlist_slot::VALUATION);
        let raised = !(budget * read_f64(rdata::F64_0_2) < was.0 as f64) && !comp;
        if raised {
            let v = valuation as f64;
            let m = ftol(v * read_f64(TRY_ADD_F64_0_01536) * v);
            let cap = budget * read_f64(rdata::F64_0_8);
            write_i32(own + shortlist_slot::MAX_PRICE, if m as f64 > cap { ftol(cap) } else { m });
        }
        let now = read_i32(own + shortlist_slot::MAX_PRICE);
        let max_price = now.max(1);
        let mut keep = |ceiling: i32, target: i32| {
            if (ceiling, target) != was {
                if let Some(at) = kept.get_mut(count as usize) {
                    *at = (i as u8, ceiling, target);
                }
                count += 1;
            }
        };
        let mut left = was.1;
        if was.1 != -1 && !staff_at(was.1 as i32).player().is_null() {
            let tp = staff_at(was.1 as i32);
            let c = Contract(exe::contract_manager_get_contract(cm, tp));
            let owner = if c.is_null() { Club(0) } else { transfer_manager_club_by_id(c.club()) };
            if !settled(tp) || !owner.is_null() && human(owner) || !table_sorted(owner, club) {
                return Offered::InOrder;
            }
            let value = exe::shortlist_manager_value_player_for_club(this, club, tp, own, &mut score, valuation, 1);
            let ask = if owner.is_null() { 0 } else { exe::contract_manager_calc_asking_price(cm, owner, club, tp, 0, 1, 1) };
            score = ftol(score as f64 * shortlist_offer_margin(ask.wrapping_sub(value), max_price, factor));
            if score >= valuation {
                keep(now, was.1); // the target is kept, and a raised ceiling with it
                continue;
            }
            score = shortlist_offer_injury_penalty(tp, valuation);
        } else {
            left = -1;
            write_i32(own + shortlist_slot::TARGET_STAFF_ID, -1);
            score = valuation;
        }
        if !table_sorted(seller, club) || !table_sorted(player.club_job(), club) {
            return Offered::InOrder;
        }
        // the player offered
        let mut value = exe::shortlist_manager_value_player_for_club(this, club, player, own, &mut cand, valuation, 1);
        let mut ask = 0;
        if !seller.is_null() {
            if o.in_crisis {
                value = value.min(player.value() as i32);
            }
            if !comp {
                ask = exe::contract_manager_calc_asking_price(cm, seller, club, player, 0, 1, 1);
            }
        }
        if fee != 0 && comp && fee < ask {
            ask = fee;
        }
        let refused = !seller.is_null() && !comp && exe::shortlist_manager_predict_selling_club_response(seller, player, value as i64, club, ask as i64, 0) == 2;
        if !refused {
            cand = ftol(cand as f64 * shortlist_offer_margin(ask.wrapping_sub(value), max_price, factor));
            cand = shortlist_offer_injury_penalty(player, cand);
            if cand >= score {
                let kind = ((flags >> 1) & 0xf) as u32;
                if !(exe::shortlist_manager_staff_interest_in_joining_club(this, player, club, 1, 0, kind, 0) < read_f64(rdata::F64_3_15)) {
                    return Offered::InOrder; // it may take him
                }
            }
        }
        keep(if raised && was.0 == -1 { now } else { was.0 }, left); // turned away: the ceiling goes back (−1 is how the original marks one not raised)
    }
    match count {
        0 => AWAY,
        1..=KEPT => Offered::Kept(count as u8, kept),
        _ => Offered::InOrder,
    }
}

/// The verdicts of the last clubs asked, kept between players.
static VERDICTS: std::sync::Mutex<Vec<Offered>> = std::sync::Mutex::new(Vec::new());

/// The clubs at once, from the best down, until five more have him on their lists (`count` of them do). Returns the place of the
/// first club not asked: all of them when the player is not one to ask about at once.
pub(super) unsafe fn offer_to_clubs(this: u32, player: Staff, positions: u32, count: &mut i8) -> i32 {
    let (clubs, all) = (read_usize(G_CLUB_REPUTATION_ORDER), read_i32(G_CLUB_COUNT));
    let club_at_place = |i: i32| friendly_club_by_id(read_usize(clubs + i as u32 * 4));
    // (a club takes half a microsecond, and waking the threads a hundred: a few clubs at a time would gain nothing)
    const FEW: i32 = 1024;
    let (mut from, mut size) = (0i32, FEW);
    let mut verdicts = core::mem::take(&mut *VERDICTS.lock().unwrap_or_else(|e| e.into_inner()));
    while from < all && *count < 5 {
        let Some(o) = OfferedPlayer::read(this, player, positions) else { break };
        if !settled(player) {
            // the first club to value him brings his fitness up to date
            let club = club_at_place(from);
            from += 1;
            if exe::database_is_national_team(club) == 0 && o.seller != club && player.club_job() != club
                && exe::shortlist_manager_try_add_player_to_club_shortlist(this, player, club, positions) != 0
            {
                *count = count.wrapping_add(1);
            }
            continue;
        }
        let to = (from + size).min(all);
        verdicts.clear();
        verdicts.resize((to - from) as u32 as usize, Offered::InOrder);
        const CHUNK: u32 = 32;
        let (out, n) = (verdicts.as_mut_ptr() as u32, verdicts.len());
        let found = read_usize(G_CONTRACT_LOOKUP_RESULT); // (the last contract looked up: every thread writes it, and nobody reads it after)
        crate::timed!("shortlists: clubs asked at once", crate::parallel::tasks(n.div_ceil(CHUNK as usize), crate::parallel::match_workers(), |t| {
            // (nothing here is to draw: one that did goes in order)
            Stream::blank().run(|| for k in t * (CHUNK as usize)..((t + 1) * (CHUNK as usize)).min(n) {
                let before = rng::stream_draws();
                // SAFETY: each task writes its own indices
                unsafe {
                    let verdict = offered_to(&o, club_at_place(from + k as i32));
                    *(out as *mut Offered).add(k) = if rng::stream_draws() == before { verdict } else { Offered::InOrder };
                }
            });
        }));
        write_usize(G_CONTRACT_LOOKUP_RESULT, found);
        // in the order of the clubs
        let mut may_bid = None;
        let mut may = || *may_bid.get_or_insert_with(|| exe::transfer_manager_can_club_bid_for_player(read_usize(G_TRANSFER_MANAGER), player, 0u32, core::ptr::null_mut(), 0) != 0);
        let mut next = to;
        for (i, verdict) in (from..).zip(&verdicts) {
            match verdict {
                Offered::Away { asked } => {
                    if *asked {
                        may();
                    }
                }
                Offered::Kept(n, kept) => {
                    if may() {
                        let entry = read_usize(this + shortlist_manager_fields::CLUB_SHORTLISTS).wrapping_add((read_u32(club_at_place(i).addr()) as u32).wrapping_mul(9));
                        for (slot, ceiling, target) in &kept[..*n as u32 as usize] {
                            let slot = read_usize(entry).wrapping_add(*slot as u32 * 0x25);
                            write_i32(slot + shortlist_slot::MAX_PRICE, *ceiling);
                            write_i32(slot + shortlist_slot::TARGET_STAFF_ID, *target);
                        }
                    }
                }
                Offered::InOrder => {
                    if exe::shortlist_manager_try_add_player_to_club_shortlist(this, player, club_at_place(i), positions) != 0 {
                        covered!("cpp_6 club added");
                        *count = count.wrapping_add(1);
                        next = i + 1;
                        break;
                    }
                }
            }
        }
        size = if next == to { 4 * FEW } else { FEW };
        from = next;
    }
    *VERDICTS.lock().unwrap_or_else(|e| e.into_inner()) = verdicts;
    if *count >= 5 { all } else { from }
}
