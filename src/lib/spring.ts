// A damped spring, integrated per animation frame.
//   omega: angular frequency (2π / period in seconds), how fast it moves
//   zeta:  damping ratio; 1 = no overshoot, < 1 = bouncy

export interface Spring {
  value: number;
  velocity: number;
  target: number;
}

export const spring = (value: number): Spring => ({ value, velocity: 0, target: value });

/** Builds omega from a period in seconds. */
export const period = (seconds: number) => (2 * Math.PI) / seconds;

export function step(s: Spring, dt: number, omega: number, zeta: number): void {
  // Sub-step so a long frame (tab hitch) cannot blow the integration up.
  const steps = Math.max(1, Math.ceil(dt / (1 / 120)));
  const h = dt / steps;
  for (let i = 0; i < steps; i++) {
    const accel = -omega * omega * (s.value - s.target) - 2 * zeta * omega * s.velocity;
    s.velocity += accel * h;
    s.value += s.velocity * h;
  }
}

export function atRest(s: Spring, epsilon = 0.01): boolean {
  return Math.abs(s.value - s.target) < epsilon && Math.abs(s.velocity) < epsilon;
}

export function settle(s: Spring): void {
  s.value = s.target;
  s.velocity = 0;
}
