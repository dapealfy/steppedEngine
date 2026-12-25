# Navigation and weather in Play

Start Play and press **M** to open the island map. Click a destination, then press **M** again to drive or walk. Scroll or pinch to zoom and drag to pan. **Home** centres the map on you and **0** fits the island. To cancel, open the map and use **Clear**, right-click or press **Backspace**.

The turquoise line follows the shortest route along the traffic network. The top line above the minimap gives the next instruction and distance to the turn. The second gives total distance remaining and, for a turn, the road to take. GPS recalculates as you move or switch between walking and driving. Pins clear on arrival, within 14 metres by car or 5 metres on foot.

Drivers follow one-way restrictions. Walkers can follow those streets in either direction. Both use road centres, so pedestrian shortcuts between houses are omitted. White segments connect you and the pin to the nearest streets in a straight line. They can cross walls or water. If the roads are disconnected, only the direct distance and white line appear.

Weather starts fair and follows a repeating forecast. Clouds start building after three minutes. Press **B** to cycle through overcast, rain, downpour, fair and automatic weather. A manual selection lasts until you change it or exit Play. Roads take time to dry and tyres have less grip when wet. Cover above the camera dampens rain sounds and hides nearby streaks. Weather leaves the scene's sun and clock alone.

Shallow puddles form in patches along flatter kerbs, especially on main roads and wide streets. Watch the edges of Jalan Raya Puputan in a downpour. The puddles shrink as the road dries. They are a visual effect and use the same wet-road grip as the surrounding asphalt.

## Reproducing a test drive

From the project root, run

```sh
PLAY_GPS=-303,2588 PLAY_WEATHER=downpour cargo run --release -- --screenshot /tmp/gps-rain.png --world island --drive "Jalan Raya Puputan" --ui --size 1600x1000
```

The two GPS coordinates are metres east and south of the island centre. The test driver still follows the named road. GPS advises the player and never takes over steering. Use `fair`, `overcast`, `rain` or `downpour` for a fixed weather preset.
