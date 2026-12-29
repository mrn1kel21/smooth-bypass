use super::*;

impl Page {
    pub(super) fn glows(&mut self, cx: &Cx) -> Result<()> {
        let mut old = std::mem::take(&mut self.glows);
        for (r, col) in self.out.glows.clone() {
            let r = px(r, cx.scale);
            let glow = match old.iter().position(|g| (g.0, g.1) == (r, col)) {
                Some(i) => old.swap_remove(i),
                None => {
                    let g = Glow::new(cx.gfx, r, cx.scale, col)?;
                    self.root.Children()?.InsertAtTop(&g.visual)?;
                    (r, col, g)
                }
            };
            self.glows.push(glow);
        }
        for (_, _, g) in old {
            self.drop_part(&g.visual);
        }
        Ok(())
    }
    pub(super) fn skies(&mut self, cx: &Cx) -> Result<()> {
        let (k, kids) = (cx.scale, self.root.Children()?);
        let mut old = std::mem::take(&mut self.skies).into_iter();
        let mut turns = std::mem::take(&mut self.turns).into_iter();
        for (r, col, sky) in self.out.skies.clone() {
            let at = px(r, k);
            let was = old.next();
            let turn = was.as_ref().map(|(_, _, o)| o.turn()).or_else(|| turns.next());
            let orb = match was {
                Some((place, was, orb)) if place == at && !orb.stale() => {
                    if was != col {
                        orb.color(col)?;
                    }
                    orb
                }
                other => {
                    if let Some((_, _, o)) = other {
                        self.drop_part(&o.visual);
                    }
                    let orb = Orb::new(cx.gfx, (at.cx(), at.cy()), k, col, sky, turn)?;
                    kids.InsertAtTop(&orb.visual)?;
                    orb
                }
            };
            orb.go(sky, cx.motion.dusk())?;
            self.skies.push((at, col, orb));
        }
        for (_, _, o) in old {
            self.drop_part(&o.visual);
        }
        Ok(())
    }
    pub(super) fn previews(&mut self, cx: &Cx) -> Result<()> {
        let (k, kids) = (cx.scale, self.root.Children()?);
        let mut old = std::mem::take(&mut self.previews);
        for (source, r) in &self.out.thumbs {
            let at = px(*r, k);
            if let Some(i) = old.iter().position(|p| p.suits(*source, at)) {
                let mut p = old.remove(i);
                p.go(at)?;
                self.previews.push(p);
            } else if let Ok(p) = Preview::new(cx.gfx, cx.win, *source, at, PICTURE_RADIUS * k) {
                kids.InsertAtTop(&p.visual)?;
                self.previews.push(p);
            }
        }
        for p in old {
            self.drop_part(&p.visual);
        }
        Ok(())
    }
}
