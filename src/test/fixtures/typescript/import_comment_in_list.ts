import {
  alpha, // one, two, three
  beta,
  gamma,
  delta,
  epsilon,
  zeta,
  eta,
  theta,
  type Subtype as Sub,
} from "./api";

export function use(value: Sub) {
  return [alpha, beta, gamma, delta, epsilon, zeta, eta, theta, value];
}
