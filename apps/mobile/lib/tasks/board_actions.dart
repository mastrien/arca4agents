import 'package:flutter/material.dart';

import '../models.dart';
import '../more/pair_screen.dart';
import '../store.dart';
import '../theme.dart';
import '../ui/common.dart';

class ProjectFilter extends StatelessWidget {
  final ArcaStore store;
  final Board board;
  const ProjectFilter({super.key, required this.store, required this.board});

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    return PopupMenuButton<String>(
      tooltip: 'Filtrar por projeto',
      onSelected: (value) => store.setProject(value.isEmpty ? null : value),
      itemBuilder: (_) => [
        CheckedPopupMenuItem(value: '', checked: store.project == null, child: const Text('Todos os projetos')),
        for (final p in selectableProjects(board.projects, store.project))
          CheckedPopupMenuItem(
            value: p.name,
            checked: store.project == p.name,
            child: Row(children: [ProjectDot(p.name), const SizedBox(width: 8), Text(p.name)]),
          ),
      ],
      child: Container(
        height: 36,
        padding: const EdgeInsets.symmetric(horizontal: 12),
        decoration: BoxDecoration(color: c.surface, border: Border.all(color: c.line), borderRadius: BorderRadius.circular(99)),
        child: Row(mainAxisSize: MainAxisSize.min, children: [
          if (store.project != null) ...[ProjectDot(store.project!), const SizedBox(width: 6)],
          ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 120),
            child: Text(store.project ?? 'Todos os projetos', overflow: TextOverflow.ellipsis, style: const TextStyle(fontSize: 13)),
          ),
          const SizedBox(width: 4),
          Icon(Icons.expand_more, size: 16, color: c.muted),
        ]),
      ),
    );
  }
}

class SyncButton extends StatelessWidget {
  final ArcaStore store;
  const SyncButton({super.key, required this.store});

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    final unpaired = store.peers.isEmpty;
    final dot = unpaired || store.lastSyncOk == null ? null : (store.lastSyncOk! ? c.ok : c.attentionDot);
    return IconButton(
      tooltip: unpaired ? 'Parear com o PC' : (store.lastSyncMessage ?? 'Sincronizar'),
      onPressed: unpaired
          ? () => openPair(context, store)
          : store.syncing
              ? null
              : () => store.sync(),
      icon: store.syncing
          ? const SizedBox(width: 20, height: 20, child: CircularProgressIndicator(strokeWidth: 2))
          : Stack(clipBehavior: Clip.none, children: [
              Icon(unpaired ? Icons.sync_disabled : Icons.sync, color: c.text2),
              if (dot != null)
                Positioned(
                  right: -2,
                  top: -2,
                  child: Container(
                    width: 10,
                    height: 10,
                    decoration: BoxDecoration(shape: BoxShape.circle, color: dot, border: Border.all(color: c.ground, width: 2)),
                  ),
                ),
            ]),
    );
  }
}
