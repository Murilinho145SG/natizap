//! Spelling in the composer: words no dictionary knows are underlined as
//! they are typed, and a right click on one offers corrections or to take
//! it as right from now on.

use std::ops::Range;

use gpui::prelude::*;
use gpui::{Context, Entity, Pixels, Point, Task, Window};
use natizap_spelling::Spelling;
use natizap_ui::{ContextClicked, Icon, Menu, Tr as _};

use super::ConversationView;

/// The composer's spelling, checked as it changes.
pub(super) struct Spellcheck {
    spelling: Entity<Spelling>,
    /// The words underlined, as byte ranges of the composer's text.
    misspelled: Vec<Range<usize>>,
    checking: Task<()>,
    /// The corrections offered for a word right clicked, while open.
    offer: Option<Offer>,
}

impl std::fmt::Debug for Spellcheck {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Spellcheck")
            .field("misspelled", &self.misspelled)
            .finish_non_exhaustive()
    }
}

/// Corrections for one word, found off the UI thread.
struct Offer {
    word: Range<usize>,
    at: Point<Pixels>,
    /// `None` while still being found.
    corrections: Option<Vec<String>>,
    _finding: Task<()>,
}

impl Spellcheck {
    pub(super) fn new(spelling: Entity<Spelling>) -> Self {
        Self {
            spelling,
            misspelled: Vec::new(),
            checking: Task::ready(()),
            offer: None,
        }
    }
}

impl ConversationView {
    /// Checks what the composer holds, off the UI thread, and underlines
    /// the words no dictionary knows.
    pub(super) fn check_spelling(&mut self, cx: &mut Context<Self>) {
        let composer = self.composer.read(cx);
        let (text, caret) = (composer.text().to_owned(), composer.cursor());
        // The dictionaries load the first time there is something to check.
        let speller = (self.log.read(cx).spell_check() && !text.trim().is_empty())
            .then(|| self.spelling.spelling.update(cx, Spelling::speller))
            .flatten();
        let Some(speller) = speller else {
            self.mark_misspelled(Vec::new(), cx);
            return;
        };
        self.spelling.checking = cx.spawn(async move |this, cx| {
            let checked = text.clone();
            let misspelled = cx
                .background_spawn(async move { speller.misspelled(&checked, Some(caret)) })
                .await;
            let _ = this.update(cx, |this, cx| {
                // Typing went on meanwhile: the next check will mark it.
                if this.composer.read(cx).text() == text {
                    this.mark_misspelled(misspelled, cx);
                }
            });
        });
    }

    fn mark_misspelled(&mut self, misspelled: Vec<Range<usize>>, cx: &mut Context<Self>) {
        self.spelling.misspelled.clone_from(&misspelled);
        self.composer
            .update(cx, |composer, cx| composer.set_misspelled(misspelled, cx));
    }

    /// Offers corrections when the right click landed on a word
    /// underlined.
    pub(super) fn offer_corrections(&mut self, clicked: &ContextClicked, cx: &mut Context<Self>) {
        let Some(word) = self
            .spelling
            .misspelled
            .iter()
            .find(|word| word.start <= clicked.index && clicked.index <= word.end)
            .cloned()
        else {
            return;
        };
        let Some(speller) = self.spelling.spelling.read(cx).loaded() else {
            return;
        };
        let Some(text) = self.composer.read(cx).text().get(word.clone()) else {
            return;
        };
        let text = text.to_owned();
        let finding = cx.spawn(async move |this, cx| {
            let corrections = cx
                .background_spawn(async move { speller.suggest(&text) })
                .await;
            let _ = this.update(cx, |this, cx| {
                if let Some(offer) = &mut this.spelling.offer {
                    offer.corrections = Some(corrections);
                    cx.notify();
                }
            });
        });
        self.spelling.offer = Some(Offer {
            word,
            at: clicked.position,
            corrections: None,
            _finding: finding,
        });
        cx.notify();
    }

    fn close_corrections(&mut self, cx: &mut Context<Self>) {
        if self.spelling.offer.take().is_some() {
            cx.notify();
        }
    }

    fn correct(&mut self, correction: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(offer) = self.spelling.offer.take() else {
            return;
        };
        self.composer.update(cx, |composer, cx| {
            if composer.text().get(offer.word.clone()).is_some() {
                composer.replace(offer.word, correction, window, cx);
            }
        });
        cx.notify();
    }

    fn learn_word(&mut self, cx: &mut Context<Self>) {
        let Some(offer) = self.spelling.offer.take() else {
            return;
        };
        let word = self
            .composer
            .read(cx)
            .text()
            .get(offer.word)
            .map(str::to_owned);
        if let Some(word) = word {
            self.spelling
                .spelling
                .update(cx, |spelling, cx| spelling.learn(&word, cx));
        }
        cx.notify();
    }

    /// The menu of corrections for the word right clicked, while open.
    pub(super) fn corrections_menu(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let offer = self.spelling.offer.as_ref()?;
        let view = cx.weak_entity();
        let mut menu = Menu::new().on_dismiss({
            let view = view.clone();
            move |_, cx| {
                let _ = view.update(cx, ConversationView::close_corrections);
            }
        });
        match &offer.corrections {
            None => {
                menu = menu.action(Icon::Search, cx.tr("Finding corrections…"), |_, _| {});
            }
            Some(corrections) if corrections.is_empty() => {
                menu = menu.action(Icon::Search, cx.tr("No corrections"), |_, _| {});
            }
            Some(corrections) => {
                for correction in corrections {
                    let (view, chosen) = (view.clone(), correction.clone());
                    menu = menu.action(Icon::Edit, correction.clone(), move |window, cx| {
                        let _ = view.update(cx, |this, cx| this.correct(&chosen, window, cx));
                    });
                }
            }
        }
        menu = menu
            .separator()
            .action(Icon::Plus, cx.tr("Add to dictionary"), move |_, cx| {
                let _ = view.update(cx, ConversationView::learn_word);
            });
        Some(menu.above(offer.at))
    }
}
