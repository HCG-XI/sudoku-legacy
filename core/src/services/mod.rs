//! Google Play Games v2 & AdMob orchestration with zero hot-loop heap allocations.
//!
//! Strictly enforces `SPEC.md`:
//! - NO banner ads and NO mid-game interrupting ads.
//! - Exactly 1 Break Time interstitial after puzzle completion (if consent + ad loaded).
//! - Optional `Watch an Ad` support button in `Settings`.
//! - UMP consent gates all AdMob loading/display (`can_request_ads`).
//! - Endless leaderboard submissions require verified `EndlessCompletionProof` (`state_hash`).

use crate::game::{
    Difficulty, EndlessCompletionProof, MAX_CELLS, endless_seed, verify_endless_completion,
};
use crate::state::{ProgressStats, VictoryInfo};

// ============================================================================
// CENTRALIZED SERVICE & AD UNIT CONFIGURATION
// ============================================================================
// SWAP WITH PRODUCTION IDs BEFORE PLAY STORE RELEASE (alongside `mindpalace.toml`):
// - Update `admob_app_id` and `play_games_app_id` in `mindpalace.toml`.
// - Replace these AdMob Unit IDs and Play Console GPGS CgkI... IDs below.
pub mod ids {
    use crate::game::Difficulty;

    // --- Google Official Test AdMob Unit IDs (Android) ---
    pub const ADMOB_BREAK_INTERSTITIAL_ID: &str = "ca-app-pub-3940256099942544/1033173712";
    pub const ADMOB_WATCH_AD_REWARDED_ID: &str = "ca-app-pub-3940256099942544/5224354917";

    // --- Google Play Games v2 Leaderboard IDs ---
    pub const LEADERBOARD_TOTAL_CLEARED: &str = "CgkI_sudoku_lb_total_cleared";
    pub const LEADERBOARD_FASTEST_EASY: &str = "CgkI_sudoku_lb_fastest_easy";
    pub const LEADERBOARD_FASTEST_NORMAL: &str = "CgkI_sudoku_lb_fastest_normal";
    pub const LEADERBOARD_FASTEST_HARD: &str = "CgkI_sudoku_lb_fastest_hard";
    pub const LEADERBOARD_FASTEST_ENDLESS: &str = "CgkI_sudoku_lb_fastest_endless";
    pub const LEADERBOARD_ENDLESS_CLEARED: &str = "CgkI_sudoku_lb_endless_cleared";
    pub const LEADERBOARD_ENDLESS_STREAK: &str = "CgkI_sudoku_lb_endless_streak";

    // --- Google Play Games v2 Achievement IDs ---
    pub const ACHIEVEMENT_CLEAN_STREAK_5: &str = "CgkI_sudoku_ach_clean_streak_5";
    pub const ACHIEVEMENT_COMPLETE_EASY: &str = "CgkI_sudoku_ach_complete_easy";
    pub const ACHIEVEMENT_COMPLETE_NORMAL: &str = "CgkI_sudoku_ach_complete_normal";
    pub const ACHIEVEMENT_COMPLETE_HARD: &str = "CgkI_sudoku_ach_complete_hard";
    pub const ACHIEVEMENT_ENDLESS_UNLOCKED: &str = "CgkI_sudoku_ach_endless_unlocked";

    /// Maps `(difficulty, milestone)` to its Play Games milestone Achievement ID.
    pub const fn achievement_milestone_id(
        difficulty: Difficulty,
        milestone: u16,
    ) -> Option<&'static str> {
        match difficulty {
            Difficulty::Easy => match milestone {
                10 => Some("CgkI_sudoku_ach_easy_10"),
                20 => Some("CgkI_sudoku_ach_easy_20"),
                30 => Some("CgkI_sudoku_ach_easy_30"),
                40 => Some("CgkI_sudoku_ach_easy_40"),
                50 => Some("CgkI_sudoku_ach_easy_50"),
                60 => Some("CgkI_sudoku_ach_easy_60"),
                70 => Some("CgkI_sudoku_ach_easy_70"),
                80 => Some("CgkI_sudoku_ach_easy_80"),
                90 => Some("CgkI_sudoku_ach_easy_90"),
                100 => Some("CgkI_sudoku_ach_easy_100"),
                _ => None,
            },
            Difficulty::Normal => match milestone {
                10 => Some("CgkI_sudoku_ach_normal_10"),
                20 => Some("CgkI_sudoku_ach_normal_20"),
                30 => Some("CgkI_sudoku_ach_normal_30"),
                40 => Some("CgkI_sudoku_ach_normal_40"),
                50 => Some("CgkI_sudoku_ach_normal_50"),
                60 => Some("CgkI_sudoku_ach_normal_60"),
                70 => Some("CgkI_sudoku_ach_normal_70"),
                80 => Some("CgkI_sudoku_ach_normal_80"),
                90 => Some("CgkI_sudoku_ach_normal_90"),
                100 => Some("CgkI_sudoku_ach_normal_100"),
                _ => None,
            },
            Difficulty::Hard => match milestone {
                10 => Some("CgkI_sudoku_ach_hard_10"),
                20 => Some("CgkI_sudoku_ach_hard_20"),
                30 => Some("CgkI_sudoku_ach_hard_30"),
                40 => Some("CgkI_sudoku_ach_hard_40"),
                50 => Some("CgkI_sudoku_ach_hard_50"),
                60 => Some("CgkI_sudoku_ach_hard_60"),
                70 => Some("CgkI_sudoku_ach_hard_70"),
                80 => Some("CgkI_sudoku_ach_hard_80"),
                90 => Some("CgkI_sudoku_ach_hard_90"),
                100 => Some("CgkI_sudoku_ach_hard_100"),
                _ => None,
            },
            Difficulty::Endless => match milestone {
                10 => Some("CgkI_sudoku_ach_endless_10"),
                20 => Some("CgkI_sudoku_ach_endless_20"),
                30 => Some("CgkI_sudoku_ach_endless_30"),
                50 => Some("CgkI_sudoku_ach_endless_50"),
                100 => Some("CgkI_sudoku_ach_endless_100"),
                _ => None,
            },
        }
    }

    /// Maps `difficulty` to its fastest-clear leaderboard ID (score in milliseconds).
    pub const fn fastest_leaderboard_id(difficulty: Difficulty) -> &'static str {
        match difficulty {
            Difficulty::Easy => LEADERBOARD_FASTEST_EASY,
            Difficulty::Normal => LEADERBOARD_FASTEST_NORMAL,
            Difficulty::Hard => LEADERBOARD_FASTEST_HARD,
            Difficulty::Endless => LEADERBOARD_FASTEST_ENDLESS,
        }
    }
}

/// Fixed queue capacity for platform service commands (`SPEC`: zero runtime heap allocation).
pub const SERVICE_QUEUE_CAP: usize = 16;

/// Platform commands emitted by core gameplay and drained by `AndroidSudokuHost`.
///
/// Banner commands do not exist (`SPEC`: zero banners, zero mid-game ads).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServiceCommand {
    RequestConsent,
    LoadBreakInterstitial {
        ad_unit_id: &'static str,
    },
    ShowBreakInterstitial {
        ad_unit_id: &'static str,
    },
    LoadWatchAdRewarded {
        ad_unit_id: &'static str,
    },
    ShowWatchAdRewarded {
        ad_unit_id: &'static str,
    },
    SignInPlayGames,
    UnlockAchievement {
        achievement_id: &'static str,
    },
    SubmitScore {
        leaderboard_id: &'static str,
        score: i64,
    },
    SubmitEndlessVerifiedScore {
        leaderboard_id: &'static str,
        score: i64,
        proof: EndlessCompletionProof,
    },
    ShowAchievementsUi,
    ShowLeaderboardUi {
        leaderboard_id: Option<&'static str>,
    },
}

/// Zero-allocation AdMob + UMP + Google Play Games v2 coordinator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ServiceQueue {
    commands: [Option<ServiceCommand>; SERVICE_QUEUE_CAP],
    len: usize,
    pub startup_sent: bool,
    pub can_request_ads: bool,
    pub interstitial_loaded: bool,
    pub rewarded_loaded: bool,
    pub pending_watch_ad_show: bool,
    pub play_games_signed_in: bool,
}

impl Default for ServiceQueue {
    fn default() -> Self {
        Self::new()
    }
}

impl ServiceQueue {
    /// Creates a clean, uninitialized service coordinator.
    pub const fn new() -> Self {
        Self {
            commands: [None; SERVICE_QUEUE_CAP],
            len: 0,
            startup_sent: false,
            can_request_ads: false,
            interstitial_loaded: false,
            rewarded_loaded: false,
            pending_watch_ad_show: false,
            play_games_signed_in: false,
        }
    }

    fn push(&mut self, cmd: ServiceCommand) {
        if self.len < SERVICE_QUEUE_CAP {
            self.commands[self.len] = Some(cmd);
            self.len += 1;
        }
    }

    /// Queues initial UMP consent check and Play Games v2 sign-in once on startup.
    pub fn queue_startup(&mut self) {
        if self.startup_sent {
            return;
        }
        self.startup_sent = true;
        self.push(ServiceCommand::RequestConsent);
        self.push(ServiceCommand::SignInPlayGames);
    }

    /// Updates UMP consent state and preloads ads only once `can_request_ads == true`.
    pub fn on_consent_status(&mut self, can_request_ads: bool) {
        self.can_request_ads = can_request_ads;
        if can_request_ads && !self.interstitial_loaded {
            self.push(ServiceCommand::LoadBreakInterstitial {
                ad_unit_id: ids::ADMOB_BREAK_INTERSTITIAL_ID,
            });
            if self.pending_watch_ad_show && !self.rewarded_loaded {
                self.push(ServiceCommand::LoadWatchAdRewarded {
                    ad_unit_id: ids::ADMOB_WATCH_AD_REWARDED_ID,
                });
            }
        }
    }

    /// Updates Play Games v2 sign-in state.
    pub fn on_auth_result(&mut self, signed_in: bool) {
        self.play_games_signed_in = signed_in;
    }

    /// Tracks ad load completion and shows a requested Settings support ad when `allow_immediate_watch_ad` is true.
    pub fn on_ad_loaded(&mut self, is_rewarded: bool, allow_immediate_watch_ad: bool) {
        if is_rewarded {
            self.rewarded_loaded = true;
            if self.pending_watch_ad_show && allow_immediate_watch_ad {
                self.pending_watch_ad_show = false;
                self.rewarded_loaded = false;
                self.push(ServiceCommand::ShowWatchAdRewarded {
                    ad_unit_id: ids::ADMOB_WATCH_AD_REWARDED_ID,
                });
            }
        } else {
            self.interstitial_loaded = true;
        }
    }

    /// Preloads the next Break Time interstitial cleanly after an ad is dismissed (if consent permits).
    pub fn on_ad_dismissed(&mut self, is_rewarded: bool) {
        if is_rewarded {
            self.rewarded_loaded = false;
        } else {
            self.interstitial_loaded = false;
            if self.can_request_ads {
                self.push(ServiceCommand::LoadBreakInterstitial {
                    ad_unit_id: ids::ADMOB_BREAK_INTERSTITIAL_ID,
                });
            }
        }
    }

    /// Clears load flags when AdMob load/show fails so future breaks can retry safely.
    pub fn on_ad_error(&mut self, is_rewarded: bool) {
        if is_rewarded {
            self.rewarded_loaded = false;
            self.pending_watch_ad_show = false;
        } else {
            self.interstitial_loaded = false;
        }
    }

    /// Queues achievements, leaderboard scores (verified for Endless), and 1 Break Time interstitial after puzzle victory.
    pub fn on_puzzle_won(
        &mut self,
        info: &VictoryInfo,
        progress: &ProgressStats,
        final_grid: &[u8; MAX_CELLS],
    ) {
        // 1. Play Games Achievements (`SPEC.md` §6)
        if let Some(milestone) = info.milestone_unlocked
            && let Some(ach_id) = ids::achievement_milestone_id(info.difficulty, milestone)
        {
            self.push(ServiceCommand::UnlockAchievement {
                achievement_id: ach_id,
            });
        }
        if info.streak >= 5 {
            self.push(ServiceCommand::UnlockAchievement {
                achievement_id: ids::ACHIEVEMENT_CLEAN_STREAK_5,
            });
        }
        if info.difficulty_completed {
            let ach_id = match info.difficulty {
                Difficulty::Easy => Some(ids::ACHIEVEMENT_COMPLETE_EASY),
                Difficulty::Normal => Some(ids::ACHIEVEMENT_COMPLETE_NORMAL),
                Difficulty::Hard => Some(ids::ACHIEVEMENT_COMPLETE_HARD),
                Difficulty::Endless => None,
            };
            if let Some(id) = ach_id {
                self.push(ServiceCommand::UnlockAchievement { achievement_id: id });
            }
        }
        if info.endless_just_unlocked {
            self.push(ServiceCommand::UnlockAchievement {
                achievement_id: ids::ACHIEVEMENT_ENDLESS_UNLOCKED,
            });
        }

        // 2. Play Games Leaderboards
        let total_cleared =
            i64::from(progress.total_fixed_cleared()) + i64::from(progress.endless_cleared);
        self.push(ServiceCommand::SubmitScore {
            leaderboard_id: ids::LEADERBOARD_TOTAL_CLEARED,
            score: total_cleared,
        });

        let time_ms = i64::from(info.elapsed_secs).max(1) * 1000;
        if info.difficulty == Difficulty::Endless {
            if let Some(state_hash) = info.endless_state_hash {
                let proof = EndlessCompletionProof {
                    endless_index: info.puzzle_index,
                    seed: endless_seed(u32::from(info.puzzle_index)),
                    check_count: info.check_count,
                    elapsed_secs: info.elapsed_secs,
                    state_hash,
                };
                if verify_endless_completion(&proof, final_grid) {
                    self.push(ServiceCommand::SubmitEndlessVerifiedScore {
                        leaderboard_id: ids::LEADERBOARD_ENDLESS_CLEARED,
                        score: i64::from(progress.endless_cleared),
                        proof,
                    });
                    self.push(ServiceCommand::SubmitEndlessVerifiedScore {
                        leaderboard_id: ids::LEADERBOARD_ENDLESS_STREAK,
                        score: i64::from(
                            progress.best_clean_streaks[Difficulty::Endless.slot_index()],
                        ),
                        proof,
                    });
                    self.push(ServiceCommand::SubmitEndlessVerifiedScore {
                        leaderboard_id: ids::LEADERBOARD_FASTEST_ENDLESS,
                        score: time_ms,
                        proof,
                    });
                }
            }
        } else {
            self.push(ServiceCommand::SubmitScore {
                leaderboard_id: ids::fastest_leaderboard_id(info.difficulty),
                score: time_ms,
            });
        }

        // 3. Post-puzzle Break Time Interstitial (`SPEC.md` §6: 1 after puzzle completion)
        if self.can_request_ads {
            if self.interstitial_loaded {
                self.interstitial_loaded = false;
                self.push(ServiceCommand::ShowBreakInterstitial {
                    ad_unit_id: ids::ADMOB_BREAK_INTERSTITIAL_ID,
                });
            } else {
                self.push(ServiceCommand::LoadBreakInterstitial {
                    ad_unit_id: ids::ADMOB_BREAK_INTERSTITIAL_ID,
                });
            }
        }
    }

    /// Triggers an optional user-initiated ad from `Settings -> Watch an Ad`.
    pub fn on_watch_ad_requested(&mut self) {
        if !self.can_request_ads {
            self.pending_watch_ad_show = true;
            self.push(ServiceCommand::RequestConsent);
            return;
        }
        if self.rewarded_loaded {
            self.rewarded_loaded = false;
            self.pending_watch_ad_show = false;
            self.push(ServiceCommand::ShowWatchAdRewarded {
                ad_unit_id: ids::ADMOB_WATCH_AD_REWARDED_ID,
            });
        } else {
            self.pending_watch_ad_show = true;
            self.push(ServiceCommand::LoadWatchAdRewarded {
                ad_unit_id: ids::ADMOB_WATCH_AD_REWARDED_ID,
            });
        }
    }

    /// Opens Google Play Games Leaderboards UI (requesting sign-in first if needed).
    pub fn on_show_leaderboard(&mut self) {
        if !self.play_games_signed_in {
            self.push(ServiceCommand::SignInPlayGames);
        }
        self.push(ServiceCommand::ShowLeaderboardUi {
            leaderboard_id: None,
        });
    }

    /// Opens Google Play Games Achievements UI (requesting sign-in first if needed).
    pub fn on_show_achievements(&mut self) {
        if !self.play_games_signed_in {
            self.push(ServiceCommand::SignInPlayGames);
        }
        self.push(ServiceCommand::ShowAchievementsUi);
    }

    /// Drains queued service commands into `out`, returning the count written.
    pub fn drain(&mut self, out: &mut [ServiceCommand; SERVICE_QUEUE_CAP]) -> usize {
        let count = self.len;
        for (dst, src) in out[..count]
            .iter_mut()
            .zip(self.commands[..count].iter_mut())
        {
            if let Some(cmd) = src.take() {
                *dst = cmd;
            }
        }
        self.len = 0;
        count
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{compute_endless_state_hash, generate_endless_board};

    const DUMMY_CMD: ServiceCommand = ServiceCommand::RequestConsent;

    #[test]
    fn test_ad_unit_ids_match_google_official_test_units() {
        assert_eq!(
            ids::ADMOB_BREAK_INTERSTITIAL_ID,
            "ca-app-pub-3940256099942544/1033173712"
        );
        assert_eq!(
            ids::ADMOB_WATCH_AD_REWARDED_ID,
            "ca-app-pub-3940256099942544/5224354917"
        );
    }

    #[test]
    fn consent_gates_ad_loading_and_enforces_break_time_only_interstitial() {
        let mut q = ServiceQueue::new();
        let mut out = [DUMMY_CMD; SERVICE_QUEUE_CAP];

        q.queue_startup();
        let n = q.drain(&mut out);
        assert_eq!(n, 2);
        assert_eq!(out[0], ServiceCommand::RequestConsent);
        assert_eq!(out[1], ServiceCommand::SignInPlayGames);

        // Before consent, Watch an Ad only asks for consent, never loads an ad.
        q.on_watch_ad_requested();
        let n = q.drain(&mut out);
        assert_eq!(n, 1);
        assert_eq!(out[0], ServiceCommand::RequestConsent);

        // Once consent allows ads, Break Interstitial + pending Watch Ad rewarded preload cleanly.
        q.on_consent_status(true);
        let n = q.drain(&mut out);
        assert_eq!(n, 2);
        assert_eq!(
            out[0],
            ServiceCommand::LoadBreakInterstitial {
                ad_unit_id: ids::ADMOB_BREAK_INTERSTITIAL_ID
            }
        );
        assert_eq!(
            out[1],
            ServiceCommand::LoadWatchAdRewarded {
                ad_unit_id: ids::ADMOB_WATCH_AD_REWARDED_ID
            }
        );

        // Interstitial becomes ready, and Break Time shows exactly 1 interstitial on puzzle win.
        q.on_ad_loaded(false, false);
        let progress = ProgressStats::default();
        let info = VictoryInfo {
            difficulty: Difficulty::Normal,
            puzzle_index: 0,
            elapsed_secs: 90,
            check_count: 1,
            clean_solve: true,
            streak: 1,
            milestone_unlocked: None,
            difficulty_completed: false,
            endless_just_unlocked: false,
            endless_state_hash: None,
        };
        let grid = [0u8; MAX_CELLS];
        q.on_puzzle_won(&info, &progress, &grid);
        let n = q.drain(&mut out);
        assert!(out[..n].contains(&ServiceCommand::ShowBreakInterstitial {
            ad_unit_id: ids::ADMOB_BREAK_INTERSTITIAL_ID
        }));
        assert_eq!(
            out[..n]
                .iter()
                .filter(|c| matches!(c, ServiceCommand::ShowBreakInterstitial { .. }))
                .count(),
            1
        );

        // Dismissing interstitial preloads next break interstitial.
        q.on_ad_dismissed(false);
        let n = q.drain(&mut out);
        assert_eq!(n, 1);
        assert_eq!(
            out[0],
            ServiceCommand::LoadBreakInterstitial {
                ad_unit_id: ids::ADMOB_BREAK_INTERSTITIAL_ID
            }
        );
    }

    #[test]
    fn play_games_achievements_and_verified_endless_leaderboard_submission() {
        let mut q = ServiceQueue::new();
        let mut out = [DUMMY_CMD; SERVICE_QUEUE_CAP];

        let mut progress = ProgressStats {
            endless_cleared: 10,
            ..ProgressStats::default()
        };
        progress.best_clean_streaks[Difficulty::Endless.slot_index()] = 6;

        let board = generate_endless_board(9);
        let seed = endless_seed(9);
        let good_hash = compute_endless_state_hash(seed, &board.solution, 1, 140);
        let good_info = VictoryInfo {
            difficulty: Difficulty::Endless,
            puzzle_index: 9,
            elapsed_secs: 140,
            check_count: 1,
            clean_solve: true,
            streak: 6,
            milestone_unlocked: Some(10),
            difficulty_completed: false,
            endless_just_unlocked: true,
            endless_state_hash: Some(good_hash),
        };

        q.on_puzzle_won(&good_info, &progress, &board.solution);
        let n = q.drain(&mut out);
        assert!(out[..n].contains(&ServiceCommand::UnlockAchievement {
            achievement_id: ids::achievement_milestone_id(Difficulty::Endless, 10).unwrap(),
        }));
        assert!(out[..n].contains(&ServiceCommand::UnlockAchievement {
            achievement_id: ids::ACHIEVEMENT_CLEAN_STREAK_5,
        }));
        assert!(out[..n].contains(&ServiceCommand::UnlockAchievement {
            achievement_id: ids::ACHIEVEMENT_ENDLESS_UNLOCKED,
        }));
        assert_eq!(
            out[..n]
                .iter()
                .filter(|c| matches!(c, ServiceCommand::SubmitEndlessVerifiedScore { .. }))
                .count(),
            3
        );

        // Tampered state_hash MUST suppress Endless leaderboard submission.
        let mut bad_info = good_info;
        bad_info.endless_state_hash = Some(good_hash ^ 0xDEAD);
        q.on_puzzle_won(&bad_info, &progress, &board.solution);
        let n = q.drain(&mut out);
        assert_eq!(
            out[..n]
                .iter()
                .filter(|c| matches!(c, ServiceCommand::SubmitEndlessVerifiedScore { .. }))
                .count(),
            0
        );
    }
}
