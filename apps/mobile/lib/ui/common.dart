import 'package:flutter/material.dart';

import '../theme.dart';

class ProjectDot extends StatelessWidget {
  final String name;
  final double size;
  const ProjectDot(this.name, {super.key, this.size = 8});

  @override
  Widget build(BuildContext context) => Container(
        width: size,
        height: size,
        decoration: BoxDecoration(color: projectColor(name), borderRadius: BorderRadius.circular(2)),
      );
}

/// Tag com o tom do projeto, usada no histórico.
class ProjectPill extends StatelessWidget {
  final String name;
  const ProjectPill(this.name, {super.key});

  @override
  Widget build(BuildContext context) {
    final color = projectColor(name);
    return Container(
      padding: const EdgeInsets.fromLTRB(7, 1, 8, 1),
      decoration: BoxDecoration(
        color: color.withValues(alpha: 0.12),
        border: Border.all(color: color.withValues(alpha: 0.35)),
        borderRadius: BorderRadius.circular(99),
      ),
      child: Row(mainAxisSize: MainAxisSize.min, children: [
        ProjectDot(name, size: 7),
        const SizedBox(width: 5),
        Text(name, style: TextStyle(fontSize: 11, fontWeight: FontWeight.w500, color: context.arca.text2)),
      ]),
    );
  }
}

class StatusDot extends StatelessWidget {
  final String activity;
  const StatusDot(this.activity, {super.key});

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    final hollow = activity == 'possibly_stopped' || activity == 'ended';
    return Container(
      width: 9,
      height: 9,
      decoration: BoxDecoration(
        shape: BoxShape.circle,
        color: hollow ? null : (activity == 'waiting' ? c.attentionDot : c.ok),
        border: hollow ? Border.all(color: c.idle, width: 1.5) : null,
      ),
    );
  }
}

/// Bloco branco com borda, a "superfície" das listas.
class Panel extends StatelessWidget {
  final Widget child;
  final EdgeInsetsGeometry padding;
  final Color? color;
  final Color? border;
  const Panel({super.key, required this.child, this.padding = const EdgeInsets.fromLTRB(16, 14, 16, 14), this.color, this.border});

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    return Container(
      width: double.infinity,
      padding: padding,
      decoration: BoxDecoration(
        color: color ?? c.surface,
        borderRadius: BorderRadius.circular(14),
        border: Border.all(color: border ?? c.line),
      ),
      child: child,
    );
  }
}

class SectionTitle extends StatelessWidget {
  final String text;
  final Color? color;
  const SectionTitle(this.text, {super.key, this.color});

  @override
  Widget build(BuildContext context) => Padding(
        padding: const EdgeInsets.only(bottom: 8),
        child: Text(text, style: TextStyle(fontSize: 13, fontWeight: FontWeight.w600, color: color ?? context.arca.muted)),
      );
}

class ScreenHeader extends StatelessWidget {
  final String title;
  final Widget? trailing;
  final bool back;
  const ScreenHeader(this.title, {super.key, this.trailing, this.back = false});

  @override
  Widget build(BuildContext context) => Padding(
        padding: EdgeInsets.fromLTRB(back ? 4 : 16, 12, 12, 8),
        child: Row(children: [
          if (back) IconButton(tooltip: 'Voltar', onPressed: () => Navigator.pop(context), icon: const Icon(Icons.arrow_back)),
          Expanded(child: Text(title, style: TextStyle(fontSize: back ? 19 : 22, fontWeight: back ? FontWeight.w600 : FontWeight.w700))),
          ?trailing,
        ]),
      );
}

class AgentChip extends StatelessWidget {
  final String agent;
  const AgentChip(this.agent, {super.key});

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 1),
      decoration: BoxDecoration(color: c.agentTint, borderRadius: BorderRadius.circular(5)),
      child: Text(agent, style: TextStyle(fontFamily: mono, fontSize: 11, color: c.agent)),
    );
  }
}
