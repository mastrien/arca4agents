import 'package:flutter/material.dart';

import '../ui/dates.dart';

const repeatPresets = [3, 7, 14, 15, 30];

String startDayLabel(DateTime d, int offset) {
  if (offset == 0) return 'Hoje · ${ddmm(d)}';
  if (offset == 1) return 'Amanhã · ${ddmm(d)}';
  return '${weekdayShortNames[d.weekday - 1]} · ${ddmm(d)}';
}

DateTime nextPeriodicOnOrAfter(DateTime anchor, int intervalDays, DateTime from) {
  final a = DateUtils.dateOnly(anchor);
  final f = DateUtils.dateOnly(from);
  if (!a.isBefore(f)) return a;
  final elapsed = f.difference(a).inDays;
  final k = (elapsed + intervalDays - 1) ~/ intervalDays;
  return DateTime(a.year, a.month, a.day + k * intervalDays);
}

int clampRepeatDays(int raw) => raw.clamp(2, 3650);
