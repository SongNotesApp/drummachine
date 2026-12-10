/// The arithmetic behind the arrangement lane's zoom and clip moves, apart from the widgets so it can be tested (and flipped) on its own.
library;

import 'dart:math' as math;

/// Ticks in a bar (960 a beat, four beats): the unit clips start and end in, on the Rust side too.
const int kBarTicks = 3840;

/// Which way two fingers zoom the arrangement lane. false (as shipped, Michael's correction of 2026-12-10) is the usual phone way:
/// fingers moving APART (a spread) zoom IN, fingers moving TOGETHER (a pinch) zoom OUT. Set this to true for the other way round
/// (pinch zooms in, spread zooms out); nothing else needs to change.
const bool kPinchZoomsIn = false;

/// How far the lane zooms out and in (1 is 44 px a bar). At 64 a 1/64 step is as wide as a bar is at 1.
const double kLaneZoomMin = 0.5;
const double kLaneZoomMax = 64;

/// What the zoom is multiplied by for a two-finger gesture whose fingers are now [scale] times as far apart as when it began
/// (below 1 is a pinch, above 1 a spread). Above 1 zooms in. [pinchZoomsIn] is [kPinchZoomsIn] unless a test says otherwise.
double laneZoomFactor(double scale, {bool pinchZoomsIn = kPinchZoomsIn}) {
  if (!scale.isFinite || scale <= 0) return 1;
  return pinchZoomsIn ? 1 / scale : scale;
}

double clampLaneZoom(double zoom) =>
    zoom.isFinite ? zoom.clamp(kLaneZoomMin, kLaneZoomMax).toDouble() : 1;

/// [ticks] snapped to the nearest step of a bar split into [division] steps (1 is whole bars), never before the start.
int snapClipTicks(num ticks, int division) {
  final step = kBarTicks ~/ (division < 1 ? 1 : division);
  final snapped = (ticks / step).round() * step;
  return snapped < 0 ? 0 : snapped;
}

int _gcd(int a, int b) => b == 0 ? a : _gcd(b, a % b);

/// Where a clip starts, as the Rust side says it: "bar 3", "bar 3, beat 2" or "bar 3 + 3/64 of a bar".
String positionText(int ticks) {
  final bar = ticks ~/ kBarTicks + 1;
  final rest = ticks % kBarTicks;
  if (rest == 0) return 'bar $bar';
  if (rest % 960 == 0) return 'bar $bar, beat ${rest ~/ 960 + 1}';
  final g = _gcd(rest, kBarTicks);
  return 'bar $bar + ${rest ~/ g}/${kBarTicks ~/ g} of a bar';
}

/// Height of the bar over the lane's clips where the loop range is drawn and dragged (the bar numbers sit on it), in dp.
const double kLoopRowHeight = 26;

/// How far outside a loop range's edge a finger still grabs that edge's handle, in dp. The handle sits outside the range so the two
/// never overlap, however short the range is; inside the range a drag starts a new one.
const double kLoopGrab = 28;

/// The tick under content x [dx] (dp from the lane's start) at [perBar] dp a bar, not snapped (the engine snaps to the division).
double ticksAtX(double dx, double perBar) =>
    perBar <= 0 ? 0 : (dx / perBar * kBarTicks).clamp(0, double.infinity);

/// The hit zones of a loop range's two edge handles as (left, right) content x, for a range drawn from [startPx] to [endPx]:
/// [kLoopGrab] outside each edge and a little inside it (never more than half the range, so the two do not overlap).
((double, double) start, (double, double) end) loopHandleZones(
  double startPx,
  double endPx,
) {
  final half = (endPx - startPx) / 2;
  // inside the edge: 10 dp, or as far as the grab reaches when the edge is near the lane's start (nothing is left of it to grab)
  double inner(double edge) =>
      half.clamp(0, math.max(10, kLoopGrab - edge)).toDouble();
  final a = inner(startPx), b = inner(endPx);
  return (
    (math.max(0, startPx - kLoopGrab), startPx + a),
    (endPx - b, endPx + kLoopGrab),
  );
}

/// The room the two lanes above the pads need, in dp: the timeline, and the arrangement (its header, the loop bar with the bar numbers,
/// and room for clips). With less than this to give them they scroll in their window, which opens on the arrangement.
const double kTimelineLaneH = 36;
const double kArrangementLaneH = 76;
