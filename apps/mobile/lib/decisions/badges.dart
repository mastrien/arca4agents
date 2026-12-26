import 'package:flutter/material.dart';

import '../theme.dart';

class KindBadge extends StatelessWidget {
  final String text;
  final Color color;
  final Color background;

  const KindBadge({super.key, required this.text, required this.color, required this.background});

  @override
  Widget build(BuildContext context) {
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 7, vertical: 2),
      decoration: BoxDecoration(color: background, borderRadius: BorderRadius.circular(6)),
      child: Text(text, style: TextStyle(fontSize: 11, fontWeight: FontWeight.w600, color: color)),
    );
  }
}

class StateBadge extends StatelessWidget {
  final String state;

  const StateBadge({super.key, required this.state});

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    return switch (state) {
      'PENDING' => KindBadge(text: 'Pendente', color: c.attention, background: c.attentionTint),
      'DECIDED' => KindBadge(text: 'Decidida', color: c.accent, background: c.accentTint),
      _ => KindBadge(text: 'Cancelada', color: c.muted, background: c.recessed),
    };
  }
}
