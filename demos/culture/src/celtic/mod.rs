//! Three studies of a line: interlaced, inscribed and illuminated.
pub mod music;
pub mod scene;
use engine::{
    Demo,
    clock::Clock,
    gfx::Gpu,
    music::{Levels, Score},
};
use scene::{Canvas, Picture, Study, Visitor};

macro_rules! demo {
    ($ty:ident,$name:literal,$title:literal) => {
        pub struct $ty;
        impl Demo for $ty {
            const TITLE: &'static str = $title;
            const NAME: &'static str = $name;
            const SCORE: &'static dyn Score = &Study::$ty;
            const EXPLORE_KEYS: &'static str = "1-4 scenes, drag to look, wheel zoom, R replay";
            type Scene = Canvas;
            type Explore = Visitor;
            fn load() -> Result<Self, String> {
                Ok(Self)
            }
            fn scene(&mut self, g: &Gpu) -> Result<Canvas, String> {
                scene::canvas(g, Self::NAME)
            }
            fn scene_starts() -> Vec<f64> {
                let tempo = Self::SCORE.tempo();
                (0..4)
                    .map(|i| tempo.seconds_at(f64::from(i) * Self::SCORE.bars() / 4.))
                    .collect()
            }
            fn frame(&mut self, c: Clock, _: [u32; 2], l: &Levels) -> Picture {
                Study::$ty.picture(c, l, None)
            }
            fn explore(
                &mut self,
                e: &mut Visitor,
                c: Clock,
                _: Clock,
                _: [u32; 2],
                l: &Levels,
            ) -> Picture {
                Study::$ty.picture(c, l, Some(e))
            }
        }
    };
}
demo!(Knotwork, "knotwork", "KELLS KNOT");
demo!(Ogham, "ogham", "OGHAM");
demo!(Newgrange, "newgrange", "NEWGRANGE");

#[cfg(test)]
mod tests {
    use super::*;
    use engine::Explore;
    fn check<D: Demo<Scene = Canvas, Explore = Visitor>>() {
        let mut demo = D::load().unwrap();
        let tempo = D::SCORE.tempo();
        let starts = D::scene_starts();
        let end = engine::music::length(D::SCORE);
        assert!((150.0..=195.).contains(&end));
        assert_eq!(starts.len(), 4);
        assert_eq!(starts.first(), Some(&0.));
        let mut visitor = Visitor::new(0.);
        let l = [0.; engine::music::BANDS];
        for (i, (&a, b)) in starts
            .iter()
            .zip(starts.iter().copied().skip(1).chain([end]))
            .enumerate()
        {
            assert!(b > a);
            for t in [a + 0.001, (a + b) * 0.5, b - 0.001] {
                assert_eq!(demo.frame(tempo.clock(t), [640, 400], &l).uniform.cue[0] as usize, i);
            }
            visitor.key(&(i + 1).to_string(), 0.);
            visitor.drag(4., 7., 0.);
            visitor.wheel(1e5);
            let c = tempo.clock(end + 8.);
            assert_eq!(
                demo.explore(&mut visitor, c, c, [640, 400], &l).uniform.cue[0] as usize,
                i
            );
        }
    }
    #[test]
    fn timelines_and_exploration() {
        check::<Knotwork>();
        check::<Ogham>();
        check::<Newgrange>();
    }
    fn smoke<D: Demo>() {
        let errors = engine::smoke::smoke::<D>([640, 400]).unwrap();
        assert!(errors.is_empty(), "{errors:?}");
    }
    #[test]
    #[ignore = "requires GPU"]
    fn knotwork() {
        smoke::<Knotwork>();
    }
    #[test]
    #[ignore = "requires GPU"]
    fn ogham() {
        smoke::<Ogham>();
    }
    #[test]
    #[ignore = "requires GPU"]
    fn newgrange() {
        smoke::<Newgrange>();
    }
}
