#!/usr/bin/env bash
# The research references (references/README.md), fetched into references/
# (kept out of git: most are under their publishers' copyright). Skips any
# already there.
set -uo pipefail
cd "$(dirname "$0")/../references"
get() {
    [ -s "$1" ] && return
    curl -sSL --max-time 180 -A "Mozilla/5.0 (X11; Linux x86_64)" -o "$1" "$2" \
        && echo "fetched $1" || echo "failed $1 ($2)"
}
get amanatides-woo-1987-voxel-traversal.pdf http://www.cse.yorku.ca/~amana/research/grid.pdf
get baraff-1997-rigid-body-dynamics-1.pdf https://www.cs.cmu.edu/~baraff/sigcourse/notesd1.pdf
get baraff-1997-rigid-body-dynamics-2.pdf https://www.cs.cmu.edu/~baraff/sigcourse/notesd2.pdf
get carr-2018-gelatine-wound-ballistics.html https://pmc.ncbi.nlm.nih.gov/articles/PMC6208714/
get catto-2006-sequential-impulses.pdf https://box2d.org/files/ErinCatto_SequentialImpulses_GDC2006.pdf
get catto-2009-modeling-solving-constraints.pdf https://box2d.org/files/ErinCatto_ModelingAndSolvingConstraints_GDC2009.pdf
get catto-2011-soft-constraints.pdf https://box2d.org/files/ErinCatto_SoftConstraints_GDC2011.pdf
get catto-2013-continuous-collision.pdf https://box2d.org/files/ErinCatto_ContinuousCollision_GDC2013.pdf
get catto-2014-understanding-constraints.pdf https://box2d.org/files/ErinCatto_UnderstandingConstraints_GDC2014.pdf
get catto-2024-solver2d.html https://box2d.org/posts/2024/02/solver2d/
get de-leva-1996-segment-inertia.pdf https://ebm.ufabc.edu.br/wp-content/uploads/2013/12/Leva-1996.pdf
get fiedler-2004-fix-your-timestep.html https://gafferongames.com/post/fix_your_timestep/
get fiedler-floating-point-determinism.html https://gafferongames.com/post/floating_point_determinism/
get goldberg-1991-floating-point.html https://docs.oracle.com/cd/E19957-01/806-3568/ncg_goldberg.html
get kennedy-1996-units-of-measure-thesis.pdf https://www.cl.cam.ac.uk/techreports/UCAM-CL-TR-391.pdf
get macklin-2016-xpbd.pdf https://matthias-research.github.io/pages/publications/XPBD.pdf
get macklin-2019-small-steps.pdf https://mmacklin.com/smallsteps.pdf
get muller-2020-detailed-rigid-body-xpbd.pdf https://matthias-research.github.io/pages/publications/PBDBodies.pdf
get ryan-2023-v50-database.csv https://data.mendeley.com/public-files/datasets/4f92y6jzzh/files/3bf12661-6911-4ecf-89c6-e7a4c2c5877c/file_downloaded
get courtney-2011-blast-thresholds.pdf https://arxiv.org/pdf/1102.1508
get yin-2007-simbicon.pdf https://www.cs.ubc.ca/~van/papers/2007-siggraph-simbicon.pdf
get coros-2010-generalized-biped-walking.pdf http://www.cs.ubc.ca/~van/papers/2010-TOG-gbwc/paper.pdf
get tan-2011-stable-pd.pdf https://www.cc.gatech.edu/~turk/my_papers/stable_pd.pdf
get avian-440-replace-xpbd-joints.html https://github.com/avianphysics/avian/issues/440
get avian-1078-fix-joint-damping.html https://github.com/avianphysics/avian/pull/1078
get box2d-v3.1-release.html https://github.com/erincatto/box2d/releases/tag/v3.1.0
get rapier-joints.html https://rapier.rs/docs/user_guides/rust/joints/
get physx-5-advanced-collision.html https://nvidia-omniverse.github.io/PhysX/physx/5.4.1/docs/AdvancedCollisionDetection.html
get witkin-1997-constrained-dynamics.pdf https://www.cs.cmu.edu/~baraff/sigcourse/notesf.pdf
get guendelman-2003-nonconvex-rigid-bodies.pdf https://www.cs.ubc.ca/~rbridson/docs/rigid_bodies.pdf
get mcneely-1999-voxel-sampling.html 'https://history.siggraph.org/?p=116409'
get macklin-2020-sdf-collision.html https://di.ku.dk/english/research/groups/simulation/research-results/local-optimization-for-robust-signed-distance-field-collision/
get harada-2007-gpu-rigid-bodies.html https://developer.nvidia.com/gpugems/GPUGems3/gpugems3_ch29.html
get catto-2023-simulation-islands.html https://box2d.org/posts/2023/10/simulation-islands/
get catto-2024-determinism.html https://box2d.org/posts/2024/08/determinism/
get catto-2024-box2d-3.0.html https://box2d.org/posts/2024/08/releasing-box2d-3.0/
get catto-2020-ghost-collisions.html https://box2d.org/posts/2020/06/ghost-collisions/
get catto-2026-box3d.html https://box2d.org/posts/2026/06/announcing-box3d/
get catto-2026-replay.html https://box2d.org/posts/2026/06/replay/
get jolt-architecture.md https://raw.githubusercontent.com/jrouwe/JoltPhysics/master/Docs/Architecture.md
get gustafsson-2024-sed-teardown.txt https://softwareengineeringdaily.com/wp-content/uploads/2024/12/SED1772-Teardown.txt
get gustafsson-2024-year-summary.html https://blog.voxagon.se/2024/12/29/year-summary.html
get gustafsson-2026-teardown-multiplayer.html https://blog.voxagon.se/2026/03/13/teardown-multiplayer.html
get roblox-2018-voxel-terrain-physics.html https://about.roblox.com/newsroom/2018/01/voxel-terrain-physics
get physx-sdf-collision-guide.html https://docs.omniverse.nvidia.com/kit/docs/omni_physics/108.0/dev_guide/guides/collision_guide.html
get yeadon-1990-inertia-model.pdf 'https://dspace.lboro.ac.uk/dspace-jspui/bitstream/2134/5299/3/yeadon1990b%5B1%5D.pdf'
get patrick-1989-fbi-handgun-wounding.html https://archive.org/details/fbi-handgun-wounding-factors-and-effectiveness
get warnock-1985-cbd239-sound-transmission.html https://web.mit.edu/parmstr/Public/NRCan/CanBldgDigests/cbd239_e.html
get mutschler-2013-base-deficit.html https://pmc.ncbi.nlm.nih.gov/articles/PMC3672495/
get nij-0101.06-body-armor.pdf https://www.ojp.gov/pdffiles1/nij/223054.pdf
get wittens-2020-teardown-frame-teardown.html https://acko.net/blog/teardown-frame-teardown/
get gurney-equations.html https://en.wikipedia.org/wiki/Gurney_equations
get stam-1999-stable-fluids.pdf https://www.dgp.toronto.edu/public_user/stam/reality/Research/pdf/ns.pdf
get box2d-v3-constants.h https://raw.githubusercontent.com/erincatto/box2d/main/src/constants.h
get engineering-toolbox-friction.html https://www.engineeringtoolbox.com/friction-coefficients-d_778.html
get engineering-toolbox-rolling.html https://www.engineeringtoolbox.com/rolling-friction-resistance-d_1303.html
get wood-handbook-2021-ch7.pdf https://www.fpl.fs.usda.gov/documnts/fplgtr/fplgtr282/chapter_07_fpl_gtr282.pdf
