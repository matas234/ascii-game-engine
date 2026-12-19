// How far grass leans in the wind. xy is metres sideways for each metre up, and zw how
// fast that changes. Blades are springs, so they swing on after a gust has passed.

fn step(at: vec2i, here: vec4f, settings: Settings) -> vec4f {
    const SECONDS = 1.0 / 60.0;
    let push = wind_at(ground_at(at)) * settings.give;
    // Blades that lie flatter catch less wind.
    let goal = push / (1.0 + length(push) * 0.7);
    let pull = (goal - here.xy) * settings.stiffness - here.zw * settings.damping;
    let speed = here.zw + pull * SECONDS;
    return vec4f(here.xy + speed * SECONDS, speed);
}
