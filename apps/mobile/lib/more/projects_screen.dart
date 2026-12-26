import 'package:flutter/material.dart';

import '../models.dart';
import '../store.dart';
import '../theme.dart';
import '../ui/common.dart';

const _policies = {
  'NONE': 'Agentes só leem',
  'OWN': 'Agentes só mexem no que criaram',
  'ALL': 'Agentes gerenciam tudo',
};

void openProjects(BuildContext context, ArcaStore store) {
  Navigator.push(context, MaterialPageRoute(builder: (_) => ListenableBuilder(
        listenable: store,
        builder: (context, _) => ProjectsScreen(store: store),
      )));
}

class ProjectsScreen extends StatelessWidget {
  final ArcaStore store;

  const ProjectsScreen({super.key, required this.store});

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    final projects = store.board?.projects ?? [];
    final privateDefault = store.board?.privateDefault ?? false;
    return Scaffold(
      floatingActionButton: FloatingActionButton(
        tooltip: 'Novo projeto',
        onPressed: () => _addProject(context, store, privateDefault),
        child: const Icon(Icons.add),
      ),
      body: SafeArea(
        child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          const ScreenHeader('Projetos', back: true),
          Expanded(
            child: ListView(padding: const EdgeInsets.fromLTRB(16, 0, 16, 96), children: [
              Padding(
                padding: const EdgeInsets.only(bottom: 14),
                child: Panel(
                  padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 2),
                  child: Material(
                    type: MaterialType.transparency,
                    borderRadius: BorderRadius.circular(14),
                    clipBehavior: Clip.antiAlias,
                    child: SwitchListTile(
                      title: const Text('Privado por padrão', style: TextStyle(fontSize: 15, fontWeight: FontWeight.w500)),
                      subtitle: Text(
                        'Oculta tarefas e decisões sem projeto do MCP e cria novos projetos como privados.',
                        style: TextStyle(fontSize: 13, color: c.muted),
                      ),
                      value: privateDefault,
                      onChanged: (v) => store.setPrivateDefault(v),
                    ),
                  ),
                ),
              ),
              if (projects.isEmpty)
                Padding(
                  padding: const EdgeInsets.symmetric(vertical: 48),
                  child: Center(
                    child: Text('Nenhum projeto. As pastas vinculadas ficam no PC.', style: TextStyle(color: c.muted)),
                  ),
                )
              else
                for (final p in [...projects.where((p) => !p.muted), ...projects.where((p) => p.muted)])
                  _ProjectCard(store: store, project: p),
            ]),
          ),
        ]),
      ),
    );
  }
}

Future<void> _addProject(BuildContext context, ArcaStore store, bool privateDefault) async {
  final name = TextEditingController();
  var isPrivate = privateDefault;
  final ok = await showDialog<bool>(
    context: context,
    builder: (context) => StatefulBuilder(
      builder: (context, setDialogState) => AlertDialog(
        title: const Text('Novo projeto'),
        content: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            TextField(controller: name, autofocus: true, decoration: const InputDecoration(hintText: 'Nome')),
            const SizedBox(height: 8),
            CheckboxListTile(
              contentPadding: EdgeInsets.zero,
              controlAffinity: ListTileControlAffinity.leading,
              title: const Text('Privado'),
              subtitle: const Text('Invisível e inacessível via MCP'),
              value: isPrivate,
              onChanged: (v) => setDialogState(() => isPrivate = v ?? false),
            ),
          ],
        ),
        actions: [
          TextButton(onPressed: () => Navigator.pop(context, false), child: const Text('Cancelar')),
          FilledButton(onPressed: () => Navigator.pop(context, true), child: const Text('Criar')),
        ],
      ),
    ),
  );
  if (ok == true && name.text.trim().isNotEmpty) {
    await store.addProject(name.text, 'OWN', isPrivate: isPrivate);
  }
}

class _ProjectCard extends StatelessWidget {
  final ArcaStore store;
  final ProjectView project;

  const _ProjectCard({required this.store, required this.project});

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    return Padding(
      padding: const EdgeInsets.only(bottom: 10),
      child: Panel(
        padding: const EdgeInsets.fromLTRB(16, 12, 4, 12),
        child: Row(children: [
          Opacity(opacity: project.muted ? 0.45 : 1, child: ProjectDot(project.name, size: 10)),
          const SizedBox(width: 12),
          Expanded(
            child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
              Row(children: [
                Flexible(
                  child: Text.rich(TextSpan(children: [
                    TextSpan(text: project.name),
                    if (project.muted)
                      TextSpan(text: '  silenciado', style: TextStyle(fontSize: 12, fontWeight: FontWeight.w400, color: c.muted)),
                  ]), style: TextStyle(fontSize: 15, fontWeight: FontWeight.w500, color: project.muted ? c.muted : null)),
                ),
                if (project.private) ...[
                  const SizedBox(width: 8),
                  const _PrivatePill(),
                ],
              ]),
              const SizedBox(height: 2),
              Text('estante ${project.shelf} · carrinho ${project.cart} · feitas ${project.done}', style: TextStyle(fontSize: 13, color: c.muted)),
              Text(
                project.private ? 'Invisível no MCP · ${_policies[project.policy] ?? project.policy}' : (_policies[project.policy] ?? project.policy),
                style: TextStyle(fontSize: 13, color: c.muted),
              ),
            ]),
          ),
          _ProjectMenu(store: store, project: project),
        ]),
      ),
    );
  }
}

class _PrivatePill extends StatelessWidget {

  const _PrivatePill();

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 7, vertical: 2),
      decoration: BoxDecoration(
        color: c.attentionTint,
        borderRadius: BorderRadius.circular(999),
      ),
      child: Row(mainAxisSize: MainAxisSize.min, children: [
        Icon(Icons.lock_outline, size: 12, color: c.attention),
        const SizedBox(width: 3),
        Text('privado', style: TextStyle(fontSize: 11, fontWeight: FontWeight.w600, color: c.attention)),
      ]),
    );
  }
}

class _ProjectMenu extends StatelessWidget {
  final ArcaStore store;
  final ProjectView project;

  const _ProjectMenu({required this.store, required this.project});

  @override
  Widget build(BuildContext context) {
    return PopupMenuButton<String>(
      tooltip: 'Opções',
      onSelected: (v) => switch (v) {
        'delete' => store.deleteProject(project.id),
        'mute' => store.setMuted(project.id, !project.muted),
        'private' => store.setPrivate(project.id, !project.private),
        _ => store.setPolicy(project.id, v),
      },
      itemBuilder: (_) => [
        for (final e in _policies.entries) CheckedPopupMenuItem(value: e.key, checked: project.policy == e.key, child: Text(e.value)),
        const PopupMenuDivider(),
        PopupMenuItem(
          value: 'private',
          child: Text(project.private ? 'Tornar público (visível no MCP)' : 'Tornar privado (invisível no MCP)'),
        ),
        PopupMenuItem(
          value: 'mute',
          child: Text(project.muted ? 'Reativar (volta aos seletores)' : 'Silenciar (some dos seletores)'),
        ),
        const PopupMenuItem(value: 'delete', child: Text('Apagar (as tarefas ficam)')),
      ],
    );
  }
}
