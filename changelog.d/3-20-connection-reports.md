- **Report definitions over terminals, plug pins, connection points and cable cores:** a report
  definition can have them as its rows (`"root": "terminal"`, `"plug_pin"`, `"connection_point"`,
  `"cable_core"`), each with what is connected to it; they give the rows of the terminal, pin,
  device and cable connection diagrams (roadmap 3.20).
- **Connection reports keep their table:** the connection list and the terminal, pin, device and
  cable connection diagrams are computed again only when what they read changes; the diagrams run
  from definitions, and those of terminals and devices no longer search all connections for every
  connection point.
