// Открытие и закрытие панелей шелла: модальные (лаунчер, питание, настройки, пароль, выбор
// экрана, ответ), всплывашки бара и пиксельное меню.

use crate::app::*;
use crate::gfx::R;
use crate::{launcher, menu, net, popups};

use smithay_client_toolkit::shell::{
    wlr_layer::{Anchor, KeyboardInteractivity, Layer},
    WaylandSurface,
};

impl App {
    // ── paneles modales: lanzador, alimentación, ajustes ───────────────────────
    /// лаунчер с уже набранным запросом (`msg launcher ТЕКСТ`: `?тема`, `/отчёт`, `>htop`); открытый
    /// не закрывается, запрос в нём заменяется
    pub fn launcher_with(&mut self, q: &str) {
        if self.st.modal != Some(Modal::Launcher) || self.st.launcher.clip {
            self.toggle_modal(Modal::Launcher, false);
        }
        if self.st.modal != Some(Modal::Launcher) {
            return;
        }
        self.st.launcher.field.set(q);
        self.launcher_typed();
        self.dirty(&SKind::Modal);
    }

    pub fn toggle_modal(&mut self, m: Modal, clip: bool) {
        if self.st.locked {
            return;
        }
        let same = self.st.modal == Some(m) && (m != Modal::Launcher || self.st.launcher.clip == clip);
        // программы ↔ буфер: две отдельные поверхности (размер и namespace свои);
        // при переключении одной клавишей запрос поиска не теряется
        let keep_q = if m == Modal::Launcher && self.st.modal == Some(Modal::Launcher) && !same {
            Some(self.st.launcher.field.text.clone())
        } else {
            None
        };
        // та же клавиша при открытом мастере: спросить, а не закрыть молча
        if same && m == Modal::Settings && self.st.welcome.is_some() {
            self.welcome_ask();
            return;
        }
        if same {
            self.close_all();
            return;
        }
        // При замене поверхности убрать её до смены общего состояния: старая не должна рисовать
        // новый лаунчер или панель во время анимации закрытия.
        self.close_all_now();
        let out = self.focus_out();
        self.st.modal = Some(m);
        match m {
            Modal::Launcher => {
                self.st.apps = crate::appicons::load(&self.st.set);
                let style = self.st.set.launcher_style.clone();
                self.st.launcher.open(clip, &self.st.apps, &self.st.wm.wins);
                self.st.launcher.set_style(&style);
                if !clip && style == "style5" {
                    let dir = if !self.st.set.launcher_img_dir.trim().is_empty() {
                        aspire_px::paths::expand(&self.st.set.launcher_img_dir)
                    } else {
                        let cur = crate::wall::own(&self.st.set);
                        crate::walls::dir(&self.st.set.wall_dir, cur.as_deref())
                    };
                    self.st.launcher.load_banner(&dir, self.tx.clone());
                }
                if clip {
                    launcher::load_clip(self.tx.clone());
                    self.st.launcher.preview_start(self.tx.clone());
                }
                if let Some(q) = &keep_q {
                    if !q.trim().is_empty() {
                        self.st.launcher.field.set(q);
                        self.launcher_typed();
                    }
                }
            }
            Modal::Power => self.st.power_cur = crate::power::DEFAULT_SELECTION,
            Modal::Reply | Modal::Walls => {}
            Modal::Settings => {
                self.st.mods_here = crate::welcome::Here::probe();
                self.tab_probe();
                self.st.hex.set(&self.st.set.accent.clone());
                self.st.launcher.style_pick = None;
                self.st.launcher.img_dir_field.set(&self.st.set.launcher_img_dir.clone());
                if self.st.sel_widget == 0 {
                    self.st.sel_widget = self.st.set.widgets.first().map(|w| w.id).unwrap_or(0);
                }
            }
        }
        let (w, h) = match m {
            Modal::Launcher => launcher::size_for_items(&self.st.set.launcher_style, clip, self.st.launcher.items.len()),
            Modal::Power => crate::power::SIZE,
            Modal::Settings => crate::settings::SIZE,
            Modal::Reply => crate::reply::SIZE,
            Modal::Walls => crate::walls::size(self.st.walls.carousel, self.output_size(&out)),
        };
        let anchor = Anchor::empty();
        let margin = (0, 0, 0, 0);
        self.mk(SKind::Dim, &out, Layer::Overlay, "aspire-dim", Anchor::all(), (0, 0), (0, 0, 0, 0), -1, KeyboardInteractivity::None);
        self.mk(SKind::Modal, &out, Layer::Overlay, match m {
            Modal::Launcher => if clip { "aspire-clip" } else { "aspire-launcher" },
            Modal::Power => "aspire-power",
            Modal::Settings => "aspire-settings",
            Modal::Reply => "aspire-reply",
            Modal::Walls => "aspire-walls",
        }, anchor, (w, h + 12), margin, -1, KeyboardInteractivity::Exclusive);
        // мастер, который закрыли не пройдя: настройки возвращают в него
        if m == Modal::Settings {
            self.welcome_unpark();
        }
    }

    /// тащим настройки за заголовок: окно открывается по центру (без якоря), при первом сдвиге
    /// получает якорь сверху слева и дальше едет полями. Заголовок не уходит за край экрана
    pub fn modal_drag(&mut self, sid: u32, dx: f64, dy: f64) {
        let Some((w, h, out)) = self.surfs.get(&sid).map(|s| (s.w, s.h, s.output.clone())) else { return };
        let (ow, oh) = self.output_size(&out);
        let at = self.modal_at.filter(|m| m.0 == sid).map(|m| m.1);
        let start = *self.mdrag.get_or_insert(at.unwrap_or(((ow - w) / 2, (oh - h) / 2)));
        let nx = (start.0 + dx.round() as i32).clamp(80 - w, ow - 80);
        let ny = (start.1 + dy.round() as i32).clamp(0, (oh - 40).max(0));
        if at.is_none() {
            if let Some(s) = self.surfs.get(&sid) {
                s.layer.set_anchor(Anchor::TOP | Anchor::LEFT);
            }
        }
        self.modal_at = Some((sid, (nx, ny)));
        self.move_surface(sid, nx, ny);
    }

    pub fn close_modal(&mut self) {
        self.close_modal_with(true);
    }

    pub(crate) fn close_modal_now(&mut self) {
        self.close_modal_with(false);
    }

    fn close_modal_with(&mut self, animate: bool) {
        if self.st.modal.is_none() {
            if !animate {
                self.destroy_kind(&SKind::Modal);
                self.destroy_kind(&SKind::Dim);
            }
            return;
        }
        // следующее окно снова откроется по центру
        self.modal_at = None;
        self.keys_capture(None);
        if self.st.modal == Some(Modal::Walls) {
            self.walls_free();
        }
        if self.st.modal == Some(Modal::Settings) {
            self.settings_remember();
            self.sets_free();
            self.welcome_park();
            self.st.wifi_qr = None;
            self.st.wifi_qr_note.clear();
            self.st.wifi_qr_busy = false;
        }
        let reopen_launcher_tab = if self.st.modal == Some(Modal::Launcher) {
            let ret = self.st.launcher.return_settings && animate;
            self.st.launcher.return_settings = false;
            self.st.launcher.thumbs_free();
            self.st.launcher.restore_preview_style(&mut self.st.set);
            ret
        } else {
            false
        };
        if self.st.modal == Some(Modal::Reply) {
            self.st.reply.field.wipe();
        }
        // код настроек и выбора обоев велик, а нужен изредка: через полминуты — из памяти. После
        // лаунчера и прочих частых окон — нет: выгрузка задевает и горячий код (бар, тик), а он
        // тут же читается с диска обратно
        if matches!(self.st.modal, Some(Modal::Settings | Modal::Walls)) {
            self.shed_at = Some(std::time::Instant::now() + std::time::Duration::from_secs(30));
        }
        self.st.modal = None;
        self.st.field_focus = None;
        self.st.keys.capture = None;
        if animate {
            self.close_kind(&SKind::Modal);
            self.close_kind(&SKind::Dim);
        } else {
            self.destroy_kind(&SKind::Modal);
            self.destroy_kind(&SKind::Dim);
        }
        if reopen_launcher_tab {
            self.st.stab = "launcher";
            self.toggle_modal(Modal::Settings, false);
        }
    }

    // ── burbujas de la barra ─────────────────────────────────────────────────────
    /// всплывашка бара; at — точка на мониторе у модуля, который её открыл (x — середина у
    /// верхнего и нижнего бара, y — у бокового)
    pub fn open_popup(&mut self, kind: &'static str, out: &str, at: (i32, i32)) {
        let same = self.st.popup_is(kind);
        if same {
            self.close_popup();
            self.close_menu();
            return;
        }
        self.close_all_now();
        self.st.popup = Some(Popup { kind, at: (out.to_string(), at.0, at.1), back: None });
        self.lyrics_want();
        // модули бара рисуют, открыта ли их всплывашка (стрелка трея, календарь)
        self.dirty(&SKind::Bar);
        match kind {
            "net" => net::refresh_wifi(self.tx.clone()),
            "control" => {
                net::refresh_wifi(self.tx.clone());
                self.wall_need();
            }
            "bt" => net::refresh_bt(self.tx.clone()),
            "profile" => crate::profile::refresh(None, self.tx.clone()),
            "cal" => self.st.cal_month = 0,
            "bright" => self.ddc_want(true),
            _ => {}
        }
        self.viz_sync();
        let (w, h) = popups::size(kind, &self.st);
        self.mk_catcher(out);
        let (x, top) = self.popup_place(out, at, w, h);
        let id = self.mk(SKind::Popup, out, Layer::Top, "aspire-popup", Anchor::TOP | Anchor::LEFT, (w, h + 12), (top, 0, 0, x), -1, KeyboardInteractivity::OnDemand);
        if let Some(s) = self.surfs.get_mut(&id) {
            s.margin = (x, top);
            s.applied = s.margin;
        }
    }

    /// левый верхний угол поверхности всплывашки w×h. Видимый край — в 6 px от бара (где бы он ни
    /// был); содержимое внутри поверхности опущено на высоту подъёма (12), поэтому сама поверхность
    /// выше на неё. Прибита к левому верхнему углу: от него меню трея ищет свою строку, а выросшая
    /// всплывашка (список сетей) встаёт заново, не уходя под нижний бар
    fn popup_place(&self, out: &str, at: (i32, i32), w: i32, h: i32) -> (i32, i32) {
        let (ow, oh) = self.output_size(out);
        let (bt, br, bb, bl) = self.bar_reserve(out);
        let (x, y) = if bl > 0 || br > 0 {
            // боковой бар: рядом с ним, по высоте — напротив модуля
            let x = if bl > 0 { bl + 6 } else { ow - br - 6 - w };
            (x.max(0), (at.1 - h / 2).clamp(6, (oh - h - 6).max(6)))
        } else if bb > 0 {
            ((at.0 - w / 2).clamp(6, (ow - w - 6).max(6)), (oh - bb - 6 - h).max(0))
        } else {
            ((at.0 - w / 2).clamp(6, (ow - w - 6).max(6)), bt + 6)
        };
        (x, (y - 12).max(0))
    }

    pub fn resize_popup(&mut self) {
        let Some(p) = &self.st.popup else { return };
        let (w, h) = popups::size(p.kind, &self.st);
        let (out, ax, ay) = p.at.clone();
        let (x, top) = self.popup_place(&out, (ax, ay), w, h);
        for s in self.surfs.values_mut() {
            if s.kind == SKind::Popup && !s.closing && (s.w != w || s.h != h + 12 || s.margin != (x, top)) {
                s.layer.set_size(w as u32, (h + 12) as u32);
                s.layer.set_margin(top, 0, 0, x);
                s.layer.commit();
                s.margin = (x, top);
                s.applied = s.margin;
            }
        }
    }

    pub fn close_popup(&mut self) {
        self.close_popup_with(true);
    }

    pub(crate) fn close_popup_now(&mut self) {
        self.close_popup_with(false);
    }

    fn close_popup_with(&mut self, animate: bool) {
        let had_popup = self.st.popup.take().is_some();
        if had_popup {
            self.dirty(&SKind::Bar);
            self.st.field_focus = None;
            self.st.wifi_target.clear();
            self.st.wifi_pass.wipe();
            self.viz_sync();
        }
        if had_popup || !animate {
            if animate {
                self.close_kind(&SKind::Popup);
            } else {
                self.destroy_kind(&SKind::Popup);
            }
            if self.st.menu.is_none() {
                if animate {
                    self.close_kind(&SKind::Catcher);
                } else {
                    self.destroy_kind(&SKind::Catcher);
                }
            }
        }
    }

    /// прозрачный ловец кликов мимо всплывашки (бар остаётся живым)
    pub fn mk_catcher(&mut self, out: &str) {
        // при переключении на другой монитор старый Catcher уходит, чтобы клики ловились на нужном экране
        for cid in self.find(&SKind::Catcher) {
            if self.surfs.get(&cid).is_some_and(|s| s.output != out) {
                self.destroy(cid);
            }
        }
        if self.find_on(&SKind::Catcher, out).is_none() {
            let id = self.mk(SKind::Catcher, out, Layer::Top, "aspire-catch", Anchor::all(), (0, 0), (0, 0, 0, 0), -1, KeyboardInteractivity::None);
            // ловит всё, кроме самого бара: бар живой, а поля вокруг плавающего — нет
            let (w, h) = self.output_size(out);
            let mut rs = vec![R::new(0, 0, w, h)];
            if let Some(b) = self.bar_rect(out) {
                rs = vec![R::new(0, 0, w, b.y), R::new(0, b.y, b.x, b.h), R::new(b.right(), b.y, w - b.right(), b.h), R::new(0, b.bottom(), w, h - b.bottom())];
                rs.retain(|r| r.w > 0 && r.h > 0);
            }
            if let Some(s) = self.surfs.get_mut(&id) {
                s.input = Some(rs);
            }
        }
    }

    // ── menú ────────────────────────────────────────────────────────────────
    pub fn open_menu(&mut self, m: menu::MenuState) {
        self.close_all_now();
        let out = m.output.clone();
        let (w, h) = menu::size(&m, &mut self.res.fonts);
        let (ow, oh) = self.output_size(&out);
        // бар не закрываем, у какого бы края он ни был: меню из него встаёт рядом
        let (bt, br, bb, bl) = self.bar_reserve(&out);
        let x_min = 4 + bl;
        let x = m.x.clamp(x_min, (ow - w - 8 - br).max(x_min));
        let y_min = 4.max(bt - 4);
        let y = m.y.clamp(y_min, (oh - h - 8 - bb).max(y_min));
        self.st.menu = Some(m);
        self.mk_catcher(&out);
        self.mk(SKind::Menu, &out, Layer::Overlay, "aspire-menu", Anchor::TOP | Anchor::LEFT, (w, h + 4), (y, 0, 0, x), -1, KeyboardInteractivity::OnDemand);
    }
    pub fn close_menu(&mut self) {
        self.close_menu_with(true);
    }

    pub(crate) fn close_menu_now(&mut self) {
        self.close_menu_with(false);
    }

    fn close_menu_with(&mut self, animate: bool) {
        let had_menu = self.st.menu.take().is_some();
        if had_menu || !animate {
            if animate {
                self.close_kind(&SKind::Menu);
            } else {
                self.destroy_kind(&SKind::Menu);
            }
            if self.st.popup.is_none() {
                if animate {
                    self.close_kind(&SKind::Catcher);
                } else {
                    self.destroy_kind(&SKind::Catcher);
                }
            }
        }
    }
}
