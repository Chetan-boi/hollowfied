//! Sound effects. Gameplay code queues sounds with `Sfx::play`; one system turns them into audio.

use bevy::audio::Volume;
use bevy::prelude::*;

use crate::config::cfg;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sound {
    Slash,
    Getsuga,
    Hit,
    Crit,
    Kill,
    Dash,
    Hurt,
    Death,
    Soul,
    Heal,
    Cero,
    Lunge,
    Explode,
    Thrust,
    Mask,
    Portal,
    Pick,
    Boss,
    Bankai,
    Spawn,
    Deny,
}

const FILES: [(Sound, &str); 21] = [
    (Sound::Slash, "slash"),
    (Sound::Getsuga, "getsuga"),
    (Sound::Hit, "hit"),
    (Sound::Crit, "crit"),
    (Sound::Kill, "kill"),
    (Sound::Dash, "dash"),
    (Sound::Hurt, "hurt"),
    (Sound::Death, "death"),
    (Sound::Soul, "soul"),
    (Sound::Heal, "heal"),
    (Sound::Cero, "cero"),
    (Sound::Lunge, "lunge"),
    (Sound::Explode, "explode"),
    (Sound::Thrust, "thrust"),
    (Sound::Mask, "mask"),
    (Sound::Portal, "portal"),
    (Sound::Pick, "pick"),
    (Sound::Boss, "boss"),
    (Sound::Bankai, "bankai"),
    (Sound::Spawn, "spawn"),
    (Sound::Deny, "deny"),
];

#[derive(Resource, Default)]
pub struct Sfx {
    handles: Vec<(Sound, Handle<AudioSource>)>,
    queue: Vec<(Sound, f32)>,
    /// Seconds until each sound may play again (stops a dozen identical hits stacking into noise).
    cooldown: Vec<(Sound, f32)>,
}

impl Sfx {
    pub fn play(&mut self, sound: Sound, volume: f32) {
        if !self.queue.iter().any(|(s, _)| *s == sound) {
            self.queue.push((sound, volume));
        }
    }
}

pub fn load_sfx(mut sfx: ResMut<Sfx>, server: Res<AssetServer>) {
    sfx.handles = FILES.iter().map(|(s, name)| (*s, server.load(format!("sfx/{name}.wav")))).collect();
}

pub fn sfx_system(mut commands: Commands, time: Res<Time>, mut sfx: ResMut<Sfx>) {
    let dt = time.delta_secs();
    let sfx = &mut *sfx;
    for (_, t) in sfx.cooldown.iter_mut() {
        *t -= dt;
    }
    sfx.cooldown.retain(|(_, t)| *t > 0.0);
    let master = cfg().feel.volume;
    for (sound, volume) in sfx.queue.drain(..) {
        if master <= 0.0 || sfx.cooldown.iter().any(|(s, _)| *s == sound) {
            continue;
        }
        let Some((_, handle)) = sfx.handles.iter().find(|(s, _)| *s == sound) else { continue };
        sfx.cooldown.push((sound, 0.045));
        commands.spawn((
            AudioPlayer::new(handle.clone()),
            PlaybackSettings { volume: Volume::Linear(volume * master), ..PlaybackSettings::DESPAWN },
        ));
    }
}
