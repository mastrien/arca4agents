import 'package:flutter/material.dart';
import 'package:package_info_plus/package_info_plus.dart';

import '../changelog.dart';
import '../stats/stats_screen.dart';
import '../store.dart';
import '../tasks/review_screen.dart';
import '../theme.dart';
import '../ui/common.dart';
import '../ui/number_setting.dart';
import '../updater.dart';
import 'history_screen.dart';
import 'pair_screen.dart';
import 'projects_screen.dart';
import 'widgets_sheet.dart';

class MoreScreen extends StatelessWidget {
  final ArcaStore store;
  final AppUpdate? availableUpdate;
  final VoidCallback? onInstallUpdate;
  const MoreScreen({
    super.key,
    required this.store,
    this.availableUpdate,
    this.onInstallUpdate,
  });

  @override
  Widget build(BuildContext context) {
    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      const ScreenHeader('Mais'),
      Expanded(
        child: ListView(padding: const EdgeInsets.fromLTRB(16, 4, 16, 24), children: [
          ..._syncSection(context),
          if (store.canNotify) ..._noticesSection(context),
          const SizedBox(height: 22),
          ..._listSection(context),
          const SizedBox(height: 22),
          ..._cartSection(context),
          const SizedBox(height: 22),
          ..._reviewSection(context),
          const SizedBox(height: 22),
          ..._themeSection(),
          const SizedBox(height: 22),
          _Links(store: store, onOpenChangelog: () => _openChangelog(context)),
          const SizedBox(height: 22),
          _Version(onTap: () => _openChangelog(context)),
        ]),
      ),
    ]);
  }

  void _openChangelog(BuildContext context) => openChangelog(context, store, availableUpdate: availableUpdate, onInstallUpdate: onInstallUpdate);

  List<Widget> _syncSection(BuildContext context) {
    final c = context.arca;
    return [
      const SectionTitle('Sincronização'),
      for (final peer in store.peers) ...[
        PeerCard(store: store, peer: peer),
        const SizedBox(height: 8),
      ],
      if (store.peers.isEmpty)
        Padding(
          padding: const EdgeInsets.only(bottom: 8),
          child: Text('Ainda não pareado. O PC é o servidor: abra o Arca4agents nele e leia o QR code.', style: TextStyle(color: c.text2, height: 1.4)),
        ),
      OutlinedButton.icon(
        onPressed: () => openPair(context, store),
        icon: const Icon(Icons.qr_code_scanner, size: 20),
        label: Text(store.peers.isEmpty ? 'Parear com o PC' : 'Parear de novo'),
      ),
    ];
  }

  List<Widget> _noticesSection(BuildContext context) {
    final c = context.arca;
    return [
      const SizedBox(height: 22),
      const SectionTitle('Avisos'),
      SwitchListTile(
        contentPadding: EdgeInsets.zero,
        title: const Text('Avisar quando um agente esperar você'),
        subtitle: Text(
          store.peers.isEmpty
              ? 'Pareie com o PC para usar.'
              : 'Também avisa das decisões pendentes, mesmo com o app fechado. Só funciona no Wi-Fi, com o PC na mesma rede. O Android sincroniza a cada 15 minutos ou mais, então o aviso pode atrasar.',
          style: TextStyle(fontSize: 13, color: c.muted),
        ),
        value: store.notifyAttention,
        onChanged: store.peers.isEmpty && !store.notifyAttention ? null : store.setNotifyAttention,
      ),
      if (store.attentionProblem != null)
        Text(store.attentionProblem!, style: TextStyle(fontSize: 13, color: c.attention)),
    ];
  }

  List<Widget> _listSection(BuildContext context) {
    final c = context.arca;
    return [
      const SectionTitle('Tarefas mostradas'),
      SegmentedButton<String>(
        showSelectedIcon: false,
        segments: const [
          ButtonSegment(value: 'user', label: Text('Minhas')),
          ButtonSegment(value: 'all', label: Text('+ agentes')),
          ButtonSegment(value: 'agents', label: Text('Só agentes')),
        ],
        selected: {store.authors},
        onSelectionChanged: (s) => store.setAuthors(s.first),
      ),
      const SizedBox(height: 22),
      const SectionTitle('Ordem das tarefas'),
      SegmentedButton<String>(
        showSelectedIcon: false,
        segments: const [
          ButtonSegment(value: 'oldest', label: Text('Mais antigas')),
          ButtonSegment(value: 'newest', label: Text('Mais novas')),
          ButtonSegment(value: 'due', label: Text('Prazo')),
        ],
        selected: {store.board?.taskSort ?? 'oldest'},
        onSelectionChanged: (s) => store.setTaskSort(s.first),
      ),
      Padding(
        padding: const EdgeInsets.only(top: 6),
        child: Text('O que vem primeiro na estante e no carrinho deste celular. As diárias ficam sempre no topo.', style: TextStyle(fontSize: 13, color: c.muted)),
      ),
    ];
  }

  List<Widget> _cartSection(BuildContext context) {
    final c = context.arca;
    return [
      const SectionTitle('Limite do carrinho'),
      NumberSetting(
        value: store.board?.cartLimit,
        max: 99,
        name: 'limite',
        unit: ('tarefa', 'tarefas'),
        onChanged: store.setCartLimit,
        hint:
            'Acima dele, a contagem fica vermelha e o app sugere devolver a tarefa mais antiga à estante. Conta só as suas tarefas, sem diárias nem periódicas. Vale também no PC.',
      ),
      const SizedBox(height: 22),
      const SectionTitle('Tempo de vida no carrinho'),
      NumberSetting(
        value: store.board?.cartLifetime,
        max: 365,
        name: 'prazo',
        unit: ('dia', 'dias'),
        onChanged: store.setCartLifetime,
        hint: 'Depois desse prazo no carrinho, a tarefa ganha uma marca vermelha. Diárias e periódicas nunca vencem. Vale também no PC.',
      ),
      if (store.board?.cartLifetime != null)
        SwitchListTile(
          contentPadding: EdgeInsets.zero,
          title: const Text('Devolver sozinha à estante'),
          subtitle: Text(
            store.peers.isEmpty ? 'Acontece na virada do dia.' : 'Acontece na virada do dia, no PC.',
            style: TextStyle(fontSize: 13, color: c.muted),
          ),
          value: store.board!.cartAutoReturn,
          onChanged: (on) async {
            final messenger = ScaffoldMessenger.of(context);
            final notice = await store.setCartAutoReturn(on);
            if (notice != null) messenger.showSnackBar(SnackBar(content: Text(notice)));
          },
        ),
    ];
  }

  List<Widget> _reviewSection(BuildContext context) {
    return [
      const SectionTitle('Revisão da estante'),
      NumberSetting(
        value: store.board?.reviewWeeks ?? 4,
        max: 52,
        name: 'prazo da revisão',
        unit: ('semana', 'semanas'),
        optional: false,
        onChanged: (weeks) => store.setReviewWeeks(weeks!),
        hint: 'Tarefas da estante sem mudança por esse tempo entram na revisão, sugerida no máximo uma vez por semana. Vale também no PC.',
      ),
      Align(
        alignment: Alignment.centerLeft,
        child: TextButton(onPressed: () => openReview(context, store), child: const Text('Rever a estante agora')),
      ),
    ];
  }

  List<Widget> _themeSection() {
    return [
      const SectionTitle('Aparência'),
      SegmentedButton<ThemeMode>(
        showSelectedIcon: false,
        segments: const [
          ButtonSegment(value: ThemeMode.light, label: Text('Claro')),
          ButtonSegment(value: ThemeMode.dark, label: Text('Escuro')),
          ButtonSegment(value: ThemeMode.system, label: Text('Sistema')),
        ],
        selected: {store.themeMode},
        onSelectionChanged: (s) => store.setThemeMode(s.first),
      ),
    ];
  }
}

class _Links extends StatelessWidget {
  final ArcaStore store;
  final VoidCallback onOpenChangelog;

  const _Links({required this.store, required this.onOpenChangelog});

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    return Panel(
      padding: EdgeInsets.zero,
      child: Material(
        type: MaterialType.transparency,
        borderRadius: BorderRadius.circular(14),
        clipBehavior: Clip.antiAlias,
        child: Column(children: [
        ListTile(
          leading: const Icon(Icons.folder_outlined),
          title: const Text('Projetos'),
          trailing: const Icon(Icons.chevron_right),
          onTap: () => openProjects(context, store),
        ),
        Divider(height: 1, color: c.lineSoft),
        ListTile(
          leading: const Icon(Icons.history),
          title: const Text('Histórico'),
          trailing: const Icon(Icons.chevron_right),
          onTap: () => openHistory(context, store),
        ),
        Divider(height: 1, color: c.lineSoft),
        ListTile(
          leading: const Icon(Icons.bar_chart),
          title: const Text('Gráficos'),
          trailing: const Icon(Icons.chevron_right),
          onTap: () => openStats(context, store),
        ),
        Divider(height: 1, color: c.lineSoft),
        ListTile(
          leading: const Icon(Icons.widgets_outlined),
          title: const Text('Widgets da tela inicial'),
          subtitle: const Text('Carrinho e resumo de agentes'),
          trailing: const Icon(Icons.chevron_right),
          onTap: () => openWidgetsSheet(context, store),
        ),
        Divider(height: 1, color: c.lineSoft),
        ListTile(
          leading: const Icon(Icons.new_releases_outlined),
          title: const Text('Novidades'),
          subtitle: store.hasUnreadChangelog ? const Text('Notas desta versão') : null,
          trailing: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              if (store.hasUnreadChangelog)
                Container(
                  width: 8,
                  height: 8,
                  margin: const EdgeInsets.only(right: 8),
                  decoration: BoxDecoration(color: c.attentionDot, shape: BoxShape.circle),
                ),
              const Icon(Icons.chevron_right),
            ],
          ),
          onTap: onOpenChangelog,
        ),
        ]),
      ),
    );
  }
}

class _Version extends StatelessWidget {
  final VoidCallback onTap;

  const _Version({required this.onTap});

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    return FutureBuilder<PackageInfo>(
      future: PackageInfo.fromPlatform(),
      builder: (context, snap) => InkWell(
        borderRadius: BorderRadius.circular(8),
        onTap: onTap,
        child: Padding(
          padding: const EdgeInsets.symmetric(vertical: 6, horizontal: 12),
          child: Text(
            snap.hasData ? 'Arca4agents ${snap.data!.version}' : '',
            textAlign: TextAlign.center,
            style: TextStyle(fontSize: 12, color: c.muted),
          ),
        ),
      ),
    );
  }
}
