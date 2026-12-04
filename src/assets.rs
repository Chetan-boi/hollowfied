//! Every image handle the game uses, loaded once at startup.

use bevy::prelude::*;

#[derive(Resource)]
pub struct GameAssets {
    // Environment
    pub sand: Handle<Image>,
    pub quartz_tree: Handle<Image>,
    pub pillar: Handle<Image>,
    pub bone: Handle<Image>,
    pub bush: Handle<Image>,
    pub moon: Handle<Image>,
    pub wall: Handle<Image>,

    // FX
    pub getsuga_bankai: Handle<Image>,
    pub getsuga_shikai: Handle<Image>,
    pub shunpo: Handle<Image>,
    pub hit_spark: Handle<Image>,
    pub cero_green: Handle<Image>,
    pub cero_oscuras: Handle<Image>,
    pub shadow: Handle<Image>,
    pub slash: Handle<Image>,
    pub soul: Handle<Image>,
    pub heal: Handle<Image>,
    pub ring: Handle<Image>,
    pub portal: Handle<Image>,
    pub orb: Handle<Image>,

    // Ichigo Bankai
    pub ichigo_bankai_down: Handle<Image>,
    pub ichigo_bankai_up: Handle<Image>,
    pub ichigo_bankai_left: Handle<Image>,
    pub ichigo_bankai_down_walk: Handle<Image>,
    pub ichigo_bankai_up_walk: Handle<Image>,
    pub ichigo_bankai_right_walk: Handle<Image>,
    pub ichigo_bankai_right_stance: Handle<Image>,

    // Ichigo Hollowfied
    pub ichigo_hollow_down: Handle<Image>,
    pub ichigo_hollow_up: Handle<Image>,
    pub ichigo_hollow_right: Handle<Image>,
    pub ichigo_hollow_down_walk: Handle<Image>,
    pub ichigo_hollow_up_walk: Handle<Image>,
    pub ichigo_hollow_right_stance: Handle<Image>,

    // Ichigo Normal (Shikai)
    pub ichigo_normal_down: Handle<Image>,
    pub ichigo_normal_up: Handle<Image>,
    pub ichigo_normal_right_attack: Handle<Image>,
    pub ichigo_normal_right_dash: Handle<Image>,
    pub ichigo_normal_left_stance: Handle<Image>,
    pub ichigo_normal_left_walk: Handle<Image>,

    // Hollows
    pub hound_right: Handle<Image>,
    pub hound_up: Handle<Image>,
    pub menos_down: Handle<Image>,
    pub menos_front: Handle<Image>,
    pub menos_back: Handle<Image>,
    pub menos_right: Handle<Image>,

    // Bosses
    pub tosen_down: Handle<Image>,
    pub tosen_right: Handle<Image>,
    pub tosen_up: Handle<Image>,
    pub gin_down: Handle<Image>,
    pub gin_right: Handle<Image>,
    pub gin_right_stance: Handle<Image>,
    pub gin_up: Handle<Image>,
    pub grimmjow_down: Handle<Image>,
    pub grimmjow_up: Handle<Image>,
    pub grimmjow_right: Handle<Image>,
    pub grimmjow_down_walk: Handle<Image>,
    pub grimmjow_up_walk: Handle<Image>,
    pub grimmjow_pantera_right: Handle<Image>,
    pub ulquiorra_down: Handle<Image>,
    pub ulquiorra_up: Handle<Image>,
    pub ulquiorra_right: Handle<Image>,
    pub ulquiorra_right_walk: Handle<Image>,
    pub ulquiorra_up_walk: Handle<Image>,
    pub aizen_down: Handle<Image>,

    // Companion
    pub nel_kid_down: Handle<Image>,
}

pub fn load_assets(mut commands: Commands, s: Res<AssetServer>) {
    commands.insert_resource(GameAssets {
        sand: s.load("environment/hueco_sand_32x32.png"),
        quartz_tree: s.load("environment/quartz_tree_64x128.png"),
        pillar: s.load("environment/las_noches_pillar_32x96.png"),
        bone: s.load("environment/bone_formation_32x32.png"),
        bush: s.load("environment/dead_bush_32x32.png"),
        moon: s.load("environment/hueco_moon_64x64.png"),
        wall: s.load("environment/wall_block_32x64.png"),

        getsuga_bankai: s.load("fx/getsuga_tensho_bankai_64x48.png"),
        getsuga_shikai: s.load("fx/getsuga_tensho_shikai_64x48.png"),
        shunpo: s.load("fx/shunpo_dash_48x48.png"),
        hit_spark: s.load("fx/hit_spark_32x32.png"),
        cero_green: s.load("fx/cero_green_64x32.png"),
        cero_oscuras: s.load("fx/cero_oscuras_64x32.png"),
        shadow: s.load("fx/shadow_32x12.png"),
        slash: s.load("fx/slash_64x64.png"),
        soul: s.load("fx/soul_12x12.png"),
        heal: s.load("fx/heal_14x14.png"),
        ring: s.load("fx/ring_48x24.png"),
        portal: s.load("fx/portal_40x72.png"),
        orb: s.load("fx/orb_32x16.png"),

        ichigo_bankai_down: s.load("Ichigo/bankai/ichigo_down_standing_64x64.png"),
        ichigo_bankai_up: s.load("Ichigo/bankai/ichigo_up_standing_64x64.png"),
        ichigo_bankai_left: s.load("Ichigo/bankai/ichigo_left_standing_64x64.png"),
        ichigo_bankai_down_walk: s.load("Ichigo/bankai/ichigo_down_walking_64x64.png"),
        ichigo_bankai_up_walk: s.load("Ichigo/bankai/ichigo_up_walking_64x64.png"),
        ichigo_bankai_right_walk: s.load("Ichigo/bankai/ichigo_right_walking_64x64.png"),
        ichigo_bankai_right_stance: s.load("Ichigo/bankai/ichigo_right_stance_64x64.png"),

        ichigo_hollow_down: s.load("Ichigo/hollowfied/ichigo_down_standing_64x64.png"),
        ichigo_hollow_up: s.load("Ichigo/hollowfied/ichigo_up_standing_64x64.png"),
        ichigo_hollow_right: s.load("Ichigo/hollowfied/ichigo_right_standing_64x64.png"),
        ichigo_hollow_down_walk: s.load("Ichigo/hollowfied/ichigo_down_walking_64x64.png"),
        ichigo_hollow_up_walk: s.load("Ichigo/hollowfied/ichigo_up_walking_64x64.png"),
        ichigo_hollow_right_stance: s.load("Ichigo/hollowfied/ichigo_right_stance_64x64.png"),

        ichigo_normal_down: s.load("Ichigo/normal/ichigo_down_standing_64x64.png"),
        ichigo_normal_up: s.load("Ichigo/normal/ichigo_up_standing_64x64.png"),
        ichigo_normal_right_attack: s.load("Ichigo/normal/ichigo_right_attack_64x64.png"),
        ichigo_normal_right_dash: s.load("Ichigo/normal/ichigo_right_dash_64x64.png"),
        ichigo_normal_left_stance: s.load("Ichigo/normal/ichigo_left_stance_64x64.png"),
        ichigo_normal_left_walk: s.load("Ichigo/normal/ichigo_left_walking_64x64.png"),

        hound_right: s.load("Dog_arrancar/dog_arrancar_right_stance_64x64.png"),
        hound_up: s.load("Dog_arrancar/dog_arrancar_up_standing_64x64.png"),
        menos_down: s.load("Menos/menos_down_standing_128x128.png"),
        menos_front: s.load("Menos/menos_front_standing_128x128.png"),
        menos_back: s.load("Menos/menos_back_standing_128x128.png"),
        menos_right: s.load("Menos/menos_right_standing_128x128.png"),

        tosen_down: s.load("Tosen/tosen_down_standing_64x64.png"),
        tosen_right: s.load("Tosen/tosen_right_standing_64x64.png"),
        tosen_up: s.load("Tosen/tosen_up_standing_64x64.png"),
        gin_down: s.load("Gin/gin_down_standing_64x64.png"),
        gin_right: s.load("Gin/gin_right_standing_64x64.png"),
        gin_right_stance: s.load("Gin/gin_right_stance_64x64.png"),
        gin_up: s.load("Gin/gin_up_standing_64x64.png"),
        grimmjow_down: s.load("Grimmjow/grimmjow_down_stance_64x64.png"),
        grimmjow_up: s.load("Grimmjow/grimmjow_up_standing_64x64.png"),
        grimmjow_right: s.load("Grimmjow/grimmjow_right_stance_64x64.png"),
        grimmjow_down_walk: s.load("Grimmjow/grimmjow_down_walking_64x64.png"),
        grimmjow_up_walk: s.load("Grimmjow/grimmjow_up_walking_64x64.png"),
        grimmjow_pantera_right: s.load("Grimmjow/grimmjow_pantera_right_stance_64x64.png"),
        ulquiorra_down: s.load("Ulquiorra/ulquiorra_down_standing_64x64.png"),
        ulquiorra_up: s.load("Ulquiorra/ulquiorra_up_standing_64x64.png"),
        ulquiorra_right: s.load("Ulquiorra/ulquiorra_right_standing_64x64.png"),
        ulquiorra_right_walk: s.load("Ulquiorra/ulquiorra_right_walking_64x64.png"),
        ulquiorra_up_walk: s.load("Ulquiorra/ulquiorra_up_walking_64x64.png"),
        aizen_down: s.load("Aizen/aizen_down_standing_64x64.png"),

        nel_kid_down: s.load("nel/nel_kid_down_standing_32x32.png"),
    });
}
