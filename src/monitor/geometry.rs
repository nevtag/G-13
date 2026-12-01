//! Hit areas in the 600 x 859 device artwork coordinate system.
use eframe::egui::{Pos2, Rect};
use crate::protocol::G13Key;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Selection { Key(G13Key), Joystick(usize) }

pub(super) struct KeyArea {
    pub target: Selection,
    pub points: &'static [[f32; 2]],
}

pub(super) fn contains(points: &[[f32; 2]], point: Pos2) -> bool {
    let mut inside = false;
    for (a, b) in points.iter().zip(points.iter().cycle().skip(1)).take(points.len()) {
        if (a[1] > point.y) != (b[1] > point.y)
            && point.x < (b[0] - a[0]) * (point.y - a[1]) / (b[1] - a[1]) + a[0] {
            inside = !inside;
        }
    }
    inside
}

pub(super) fn fit(available: Rect, source: Rect) -> Rect {
    let scale = (available.width()/source.width()).min(available.height()/source.height());
    Rect::from_center_size(available.center(), source.size()*scale)
}

pub(super) fn transform(point: Pos2, source: Rect, dest: Rect) -> Pos2 {
    dest.min + (point-source.min) * (dest.width()/source.width())
}

pub(super) fn inverse(point: Pos2, source: Rect, dest: Rect) -> Pos2 {
    source.min + (point-dest.min) * (source.width()/dest.width())
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Vec2;
    #[test]
    fn zoom_transform_preserves_hit_targets() {
        let source = Rect::from_min_max(Pos2::new(0.,130.), Pos2::new(600.,650.));
        let dest = fit(Rect::from_min_size(Pos2::new(30.,70.), Vec2::new(470.,550.)),source);
        let p = Pos2::new(297.,370.);
        assert!(inverse(transform(p,source,dest),source,dest).distance(p)<0.001);
        assert!((dest.width()/dest.height()-600./520.).abs()<0.001);
    }
    #[test]
    fn slanted_key_does_not_accept_bounding_box_corner() {
        let points = [[61.,274.],[123.,279.],[121.,317.],[83.,315.]];
        assert!(contains(&points,Pos2::new(99.,299.)));
        assert!(!contains(&points,Pos2::new(62.,314.)));
    }
    #[test]
    fn every_control_has_its_own_hit_area() {
        assert_eq!(AREAS.len(), 33);
        for area in AREAS {
            let center = area.points.iter().fold(Vec2::ZERO, |a,p| a+Vec2::new(p[0],p[1])) / area.points.len() as f32;
            let center = Pos2::new(center.x,center.y);
            assert!(contains(area.points,center), "{:?}", area.target);
            assert_eq!(AREAS.iter().filter(|a|contains(a.points,center)).count(),1);
        }
    }
}

// G-key coordinates normalized from Device_Manifest.xml (offset 334, 6).
// M-key polygons follow the corresponding buttons in the same original artwork.
pub(super) const AREAS: &[KeyArea] = &[
    KeyArea { target: Selection::Key(G13Key::M1), points: &[[128.,166.],[207.,166.],[207.,185.],[148.,185.]] },
    KeyArea { target: Selection::Key(G13Key::M2), points: &[[210.,166.],[298.,166.],[297.,185.],[210.,185.]] },
    KeyArea { target: Selection::Key(G13Key::M3), points: &[[301.,166.],[389.,166.],[388.,185.],[301.,185.]] },
    KeyArea { target: Selection::Key(G13Key::MR), points: &[[392.,166.],[474.,166.],[450.,185.],[392.,185.]] },
    KeyArea { target: Selection::Key(G13Key::G1), points: &[[68.,218.],[128.,219.],[126.,257.],[64.,252.]] },
    KeyArea { target: Selection::Key(G13Key::G2), points: &[[144.,219.],[193.,219.],[192.,262.],[141.,260.]] },
    KeyArea { target: Selection::Key(G13Key::G3), points: &[[209.,219.],[258.,219.],[258.,263.],[208.,262.]] },
    KeyArea { target: Selection::Key(G13Key::G4), points: &[[275.,219.],[322.,219.],[322.,264.],[275.,264.]] },
    KeyArea { target: Selection::Key(G13Key::G5), points: &[[340.,219.],[388.,219.],[389.,262.],[340.,263.]] },
    KeyArea { target: Selection::Key(G13Key::G6), points: &[[404.,218.],[454.,218.],[456.,258.],[406.,261.]] },
    KeyArea { target: Selection::Key(G13Key::G7), points: &[[470.,218.],[531.,218.],[533.,251.],[473.,257.]] },
    KeyArea { target: Selection::Key(G13Key::G8), points: &[[61.,274.],[123.,279.],[121.,317.],[83.,315.]] },
    KeyArea { target: Selection::Key(G13Key::G9), points: &[[139.,281.],[189.,284.],[188.,320.],[136.,318.]] },
    KeyArea { target: Selection::Key(G13Key::G10), points: &[[206.,285.],[256.,286.],[256.,322.],[204.,321.]] },
    KeyArea { target: Selection::Key(G13Key::G11), points: &[[275.,286.],[323.,286.],[323.,323.],[274.,323.]] },
    KeyArea { target: Selection::Key(G13Key::G12), points: &[[340.,286.],[391.,285.],[391.,321.],[340.,322.]] },
    KeyArea { target: Selection::Key(G13Key::G13), points: &[[408.,285.],[457.,281.],[459.,317.],[409.,319.]] },
    KeyArea { target: Selection::Key(G13Key::G14), points: &[[474.,280.],[537.,274.],[513.,314.],[476.,316.]] },
    KeyArea { target: Selection::Key(G13Key::G15), points: &[[105.,345.],[186.,349.],[184.,385.],[132.,384.]] },
    KeyArea { target: Selection::Key(G13Key::G16), points: &[[203.,349.],[254.,350.],[253.,385.],[201.,386.]] },
    KeyArea { target: Selection::Key(G13Key::G17), points: &[[273.,351.],[322.,351.],[322.,387.],[272.,387.]] },
    KeyArea { target: Selection::Key(G13Key::G18), points: &[[341.,350.],[393.,349.],[394.,386.],[341.,387.]] },
    KeyArea { target: Selection::Key(G13Key::G19), points: &[[410.,349.],[491.,345.],[463.,384.],[411.,385.]] },
    KeyArea { target: Selection::Key(G13Key::G20), points: &[[154.,412.],[253.,415.],[253.,450.],[180.,448.]] },
    KeyArea { target: Selection::Key(G13Key::G21), points: &[[271.,415.],[323.,415.],[323.,450.],[271.,450.]] },
    KeyArea { target: Selection::Key(G13Key::G22), points: &[[341.,414.],[442.,412.],[413.,447.],[341.,451.]] },
    KeyArea { target: Selection::Key(G13Key::Btn1), points: &[[445.,504.],[476.,470.],[473.,565.],[445.,541.]] },
    KeyArea { target: Selection::Key(G13Key::Btn2), points: &[[483.,596.],[505.,574.],[578.,569.],[502.,624.]] },
    KeyArea { target: Selection::Joystick(2), points: &[[486.,508.],[507.,499.],[507.,519.]] },
    KeyArea { target: Selection::Joystick(3), points: &[[563.,499.],[583.,508.],[563.,519.]] },
    KeyArea { target: Selection::Joystick(0), points: &[[525.,476.],[534.,457.],[545.,476.]] },
    KeyArea { target: Selection::Joystick(1), points: &[[525.,541.],[534.,541.],[545.,561.]] },
    KeyArea { target: Selection::Key(G13Key::Stick), points: &[[529.,493.],[550.,493.],[550.,514.],[529.,514.]] },
];
