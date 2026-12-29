use crate::interface::say;
use crate::interface::tr;
pub(crate) mod actions;
pub(crate) mod files;
pub(crate) mod groups;
use crate::{
    Action::{self, *},
    icons::Icon,
    query::{Mode, NUMBERS},
    tab::{Tab, hex_string},
    theme::*,
};
use eframe::egui::*;
use std::io;

impl Tab {
    pub fn replace_match(&mut self) -> io::Result<()> {
        if self.save.is_some() {
            return Err(io::Error::other(tr("Enregistrement en cours")));
        }
        self.invalidate();
        let search = &self.search;
        let pos = search
            .index
            .filter(|&i| search.included.contains(i))
            .and_then(|i| search.hits.get(i))
            .ok_or_else(|| io::Error::other(tr("Choisissez une occurrence à remplacer")))?;
        let data = search.replacement_bytes(self.big)?;
        let n = data.len() as u64;
        self.doc
            .replace(pos..pos + search.width, data, "Remplacement")?;
        self.cursor.select(pos..pos + n);
        self.invalidate();
        Ok(())
    }
    pub(crate) fn selection_as_query(&mut self) -> io::Result<()> {
        let r = self
            .cursor
            .selection(self.doc.len())
            .ok_or_else(|| io::Error::other(tr("Sélectionnez les octets à rechercher")))?;
        if r.end - r.start > 1 << 20 {
            return Err(io::Error::other(tr("Sélection supérieure à 1 Mio")));
        }
        self.search.query = hex_string(&self.doc.snapshot().slice(r)?);
        self.search.settings.mode = Mode::Hex;
        self.search.clear();
        Ok(())
    }
}

pub fn controls(
    keys: &crate::shortcuts::Keys,
    ui: &mut Ui,
    t: &mut Tab,
    visible: &mut bool,
    focus: &mut bool,
    message: &mut String,
) -> Option<Action> {
    let mut action = None;
    let mut recall = None;
    let mut run = false;
    let mut use_selection = false;
    let mut substitute = false;
    let mut follow = None;
    let s = &mut t.search;
    let old = (s.settings, s.within, t.big, s.options);
    let mut edited = false;
    ui.horizontal_wrapped(|ui|{
        if ui.button("×").on_hover_text(tr("Fermer la recherche")).clicked(){*visible=false;}
        ui.selectable_value(&mut s.settings.mode,Mode::Hex,"Hex");
        ui.selectable_value(&mut s.settings.mode,Mode::Text,tr("Texte"));
        ui.selectable_value(&mut s.settings.mode,Mode::Number,tr("Nombre"));
        if ui.button(".*").on_hover_text(keys.hint(Expressions)).clicked(){action=Some(Expressions);}
        let hint=match s.settings.mode {
            Mode::Hex=>"DE AD ?? ?F 3?",
            Mode::Text=>tr("Chaîne de caractères"),
            Mode::Number=>tr("42 ou 10..42")
        };
        let query=ui.add(TextEdit::singleline(&mut s.query).font(TextStyle::Monospace).desired_width(228.).hint_text(hint));
        if std::mem::take(focus){query.request_focus();}
        edited=query.changed();
        let enter=query.lost_focus() && ui.input(|i|i.key_pressed(Key::Enter));
        match s.settings.mode{
            Mode::Number=>{
                let name=NUMBERS.iter().find(|(_,k)|*k==s.settings.kind).unwrap().0;
                ComboBox::from_id_salt("kind").width(94.).selected_text(name).show_ui(ui,|ui|{
                    for &(label,kind) in NUMBERS{ui.selectable_value(&mut s.settings.kind,kind,label);}
                });
                ComboBox::from_id_salt("order").width(58.).selected_text(if t.big{"BE"}else{"LE"}).show_ui(ui,|ui|{
                    ui.selectable_value(&mut t.big,false,"Little endian");
                    ui.selectable_value(&mut t.big,true,"Big endian");
                }).response.on_hover_text(tr("Ordre des octets du document"));
            }
            Mode::Text=>{
                crate::encodings::search(ui,"encoding",115.,&mut s.settings.encoding);
            }
            Mode::Hex=>{query.on_hover_text(tr("Jokers par demi-octet, chaînes UTF-8 entre guillemets et valeurs typées\nExemple — 50 4B ?? ?F \"exemple\" u16be(42)"));}
        }
        crate::query::similarity(ui,&mut s.settings);
        run=ui.add(Button::new(tr("Rechercher")).fill(colors().selection)).clicked() || enter;
        ui.toggle_value(&mut s.replace,tr("Remplacer")).on_hover_text(keys.hint(Replace));
        containers::menu::MenuButton::new("Options").config(containers::menu::MenuConfig::default().close_behavior(PopupCloseBehavior::CloseOnClickOutside)).ui(ui,|ui|{
            if ui.checkbox(&mut s.within,tr("Dans la sélection d’origine")).changed(){
                s.scope=if s.within{t.cursor.selection(t.doc.len())}else{None};
            }
            if let Some(r)=&s.scope{ui.label(mono(format!("0x{:X} → 0x{:X}",t.base.display(r.start),t.base.display(r.end-1)),colors().accent));}
            use_selection=ui.button(tr("Rechercher les octets sélectionnés")).clicked();
            if use_selection{ui.close();}
            if ui.button(tr("Jokers de longueur variable…")).clicked(){action=Some(Wildcards);ui.close();}
            ui.horizontal(|ui|{
                ui.label(tr("Alignement"));
                ui.add(DragValue::new(&mut s.settings.alignment).range(1..=1<<30).suffix(tr(" o")));
            });
            if ui.button(tr("Règles de surlignage…")).clicked(){t.rules.open=true;ui.close();}
            ui.checkbox(&mut s.settings.suffixes,tr("Suffixes de type 010 Editor")).on_hover_text(tr("Exemples — 453F,h   42,ui16   2.5,lf   Texte,e"));
            let (resolved,_)=s.settings.resolve(&s.query,t.big);
            if resolved.mode==Mode::Number && matches!(resolved.kind,hexaforge_editor::inspector::Kind::Float(_)){
                ui.horizontal(|ui|{
                    ui.label(tr("Tolérance ±"));
                    ui.add(DragValue::new(&mut s.settings.tolerance).speed(0.0001).range(0.0..=f64::MAX).max_decimals(14));
                });
            }
            if resolved.mode==Mode::Text{
                ui.checkbox(&mut s.settings.ignore_case,tr("Ignorer la casse ASCII"));
                ui.checkbox(&mut s.options.whole_word,tr("Mots entiers")).on_hover_text(tr("Lettres et chiffres Unicode, tiret bas"));
            }
            ui.separator();
            ui.checkbox(&mut s.options.live,tr("Au fil de la frappe"));
            ui.checkbox(&mut s.options.from_cursor,tr("Depuis le curseur"));
            ui.horizontal(|ui|{
                ui.label(tr("Sens"));
                ui.selectable_value(&mut s.options.upwards,false,tr("Vers le bas"));
                ui.selectable_value(&mut s.options.upwards,true,tr("Vers le haut"));
            });
            ui.checkbox(&mut s.options.wrap,tr("Reprendre à l’autre extrémité"));
            ui.separator();
            ui.checkbox(&mut s.options.count,tr("Compter seulement"));
            ui.add_enabled_ui(!s.options.count,|ui|{
                ui.horizontal(|ui|{
                    ui.checkbox(&mut s.options.limited,tr("Limiter la liste à"));
                    ui.add_enabled(s.options.limited,DragValue::new(&mut s.options.max_rows).range(1..=1_000_000_000).suffix(tr(" lignes")));
                });
            });
        });
        recall=s.group_buttons(ui,t.base);
        if s.within{ui.label(small(tr("Sélection")));}
        if s.settings.alignment>1{ui.label(small(say!("Aligné sur {}" => "Aligned to {}",s.settings.alignment)));}
        if s.options.live{ui.label(small(tr("Direct")));}
        if s.options.upwards{ui.label(small(tr("Vers le haut")));}
        if edited || old!=(s.settings,s.within,t.big,s.options){
            let mut retained=old.3;
            retained.wrap=s.options.wrap;
            retained.live=s.options.live;
            if edited || (old.0,old.1,old.2,retained)!=(s.settings,s.within,t.big,s.options){
                s.clear();
            }
            if s.options.live && !s.query.is_empty(){
                s.pending=Some(std::time::Instant::now()+std::time::Duration::from_millis(220));
            }else{s.pending=None;}
            message.clear();
        }
        if let Some(at)=s.pending{
            let now=std::time::Instant::now();
            if now>=at {run=true;}else{ui.ctx().request_repaint_after(at-now);}
        }
        if s.job.is_none() && s.width>0{
            let n=s.hits.len();
            ui.separator();
            let total=s.hits.total();
            if total==0{ui.label(small(tr("Aucun résultat")));}
            else if n==0{ui.label(mono(say!("{total} occurrences · comptage seul" => "{total} occurrences · count only"),colors().value));}
            else{
                if total>n{ui.colored_label(colors().warning,say!("Liste limitée à {n} sur {total}" => "List limited to {n} of {total}"));}
                let selected=s.index.map_or(0,|i|i+1);
                ui.label(mono(format!("{selected} / {n}"),colors().accent));
                for a in [Prev,Next]{
                    if Icon::Command(a).button(ui,"",&keys.hint(a),16.,true,false).clicked(){action=Some(a);}
                }
            }
            if let Some(note)=s.notice{ui.label(small(note));}
            if ui.button(tr("Effacer")).clicked(){action=Some(Clear);}
        }
    });
    if !s.query.is_empty() && s.query.len() <= 4096 {
        let (effective, _) = s.settings.resolve(&s.query, t.big);
        let show = s.settings.mode != Mode::Hex
            || effective.mode != Mode::Hex
            || s.query.contains(['"', '(', '?', ',']);
        if show {
            match s.settings.preview(&s.query, t.big) {
                Ok(summary) => {
                    ui.add(Label::new(mono(summary, colors().muted)).truncate());
                }
                Err(e) => {
                    ui.add(Label::new(small(e.to_string())).truncate());
                }
            }
        }
    }
    if s.replace {
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Remplacer par"));
            let input = ui.add(
                TextEdit::singleline(&mut s.replacement)
                    .font(TextStyle::Monospace)
                    .desired_width(228.)
                    .hint_text(tr("Vide pour supprimer")),
            );
            let can = t.doc.capabilities().editable() && s.index.is_some_and(|i|s.included.contains(i)) && t.save.is_none();
            substitute = ui
                .add_enabled(
                    can,
                    Button::new(if s.replacement.is_empty() && !s.pad {
                        tr("Supprimer l’occurrence")
                    } else {
                        tr("Remplacer l’occurrence")
                    }),
                )
                .clicked()
                || can && input.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            if ui.add_enabled(can,Button::new(tr("Puis précédent"))).on_hover_text(tr("Remplacer et rechercher vers le début")).clicked(){follow=Some(true);}
            if ui.add_enabled(can,Button::new(tr("Puis suivant"))).on_hover_text(tr("Remplacer et rechercher vers la fin")).clicked(){follow=Some(false);}
            let n=s.included.count(s.hits.len());
            let complete=n>0 && s.hits.len()==s.hits.total();
            if ui.add_enabled(complete && t.save.is_none() && t.doc.capabilities().editable(),Button::new(if n==s.hits.len(){tr("Tout remplacer")}else{tr("Remplacer la sélection cochée")}).fill(colors().selection)).on_hover_text(tr("Toutes les occurrences sans chevauchement, dans le sens choisi dans Options. Une seule annulation.")).on_disabled_hover_text(tr("Lancez une recherche complète, sans limite de lignes, dans un document modifiable")).clicked(){action=Some(ReplaceAll);}
            ui.checkbox(&mut s.pad,tr("Compléter par des zéros")).on_hover_text(tr("Conserver la taille du motif, sans tronquer les valeurs trop longues"));
        });
    }
    groups::show(ui, t);
    let result = if let Some(i) = recall {
        groups::recall(t, i)
    } else if let Some(backwards) = follow {
        t.replace_and_move(backwards)
    } else if substitute {
        t.replace_match()
    } else if use_selection {
        t.selection_as_query().and_then(|_| t.start_search())
    } else if run {
        t.start_search()
    } else {
        return action;
    };
    *message = result.err().map_or_else(String::new, |e| e.to_string());
    ui.ctx().request_repaint();
    action
}
