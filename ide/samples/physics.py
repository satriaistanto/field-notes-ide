"""Estimate a satellite's period for a circular orbit."""

from dataclasses import dataclass
from math import pi, sqrt

# Earth's gravitational parameter, in m³/s²
MU = 3.986004418e14
EARTH_RADIUS = 6_371_000


@dataclass(frozen=True)
class Orbit:
    altitude_km: float

    def period_minutes(self) -> float:
        radius = EARTH_RADIUS + self.altitude_km * 1_000
        seconds = 2 * pi * sqrt(radius**3 / MU)
        return seconds / 60


if __name__ == "__main__":
    satellite = Orbit(altitude_km=400)
    print(f"Orbital period: {satellite.period_minutes():.2f} min")
