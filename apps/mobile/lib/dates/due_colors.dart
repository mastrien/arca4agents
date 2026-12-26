import 'package:flutter/material.dart';

import '../theme.dart';

Color birthdayColor(BuildContext context) =>
    Theme.of(context).brightness == Brightness.dark ? const Color(0xFFF48FB1) : const Color(0xFFB83280);

Color upcomingDueColor(BuildContext context, String dueState) {
  final c = context.arca;
  return switch (dueState) {
    'overdue' => Theme.of(context).colorScheme.error,
    'today' => c.attention,
    _ => c.muted,
  };
}
