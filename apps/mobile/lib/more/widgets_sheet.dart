import 'package:flutter/material.dart';

import '../store.dart';
import '../theme.dart';
import '../ui/common.dart';

Future<void> openWidgetsSheet(BuildContext context, ArcaStore store) {
  Future<void> pin(BuildContext sheetContext, String kind) async {
    final messenger = ScaffoldMessenger.of(context);
    final ok = await store.widgetBridge.requestPinWidget(kind);
    if (sheetContext.mounted) {
      Navigator.pop(sheetContext);
    }
    if (!ok) {
      messenger
        ..hideCurrentSnackBar()
        ..showSnackBar(
          const SnackBar(
            content: Text('Adicione manualmente: pressione e segure a tela inicial › Widgets › Arca.'),
            duration: Duration(seconds: 4),
          ),
        );
    }
  }

  return showModalBottomSheet(
    context: context,
    showDragHandle: true,
    isScrollControlled: true,
    builder: (sheetContext) {
      final c = sheetContext.arca;
      return Padding(
        padding: const EdgeInsets.fromLTRB(20, 0, 20, 24),
        child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          const Text('Widgets da tela inicial', style: TextStyle(fontSize: 18, fontWeight: FontWeight.w600)),
          const SizedBox(height: 6),
          Text(
            'Acompanhe suas tarefas e agentes direto da tela inicial do celular.',
            style: TextStyle(fontSize: 13, color: c.muted),
          ),
          const SizedBox(height: 16),
          _WidgetCard(
            title: 'Arca — Carrinho',
            description: 'Mostra até 5 tarefas do carrinho com sequência das diárias, prazos e atalho + para adicionar.',
            onAdd: () => pin(sheetContext, 'cart'),
          ),
          const SizedBox(height: 10),
          _WidgetCard(
            title: 'Arca — Agentes e resumo',
            description: 'Faixa de atenção, contadores clicáveis (Carrinho, Feito, Datas, Agentes) e sessões recentes.',
            onAdd: () => pin(sheetContext, 'agents'),
          ),
        ]),
      );
    },
  );
}

class _WidgetCard extends StatelessWidget {
  final String title;
  final String description;
  final VoidCallback onAdd;

  const _WidgetCard({required this.title, required this.description, required this.onAdd});

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    return Panel(
      child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Text(title, style: const TextStyle(fontSize: 15, fontWeight: FontWeight.w600)),
        const SizedBox(height: 4),
        Text(
          description,
          style: TextStyle(fontSize: 13, color: c.text2),
        ),
        const SizedBox(height: 10),
        FilledButton.tonalIcon(
          onPressed: onAdd,
          icon: const Icon(Icons.add_to_home_screen, size: 18),
          label: const Text('Adicionar à tela inicial'),
        ),
      ]),
    );
  }
}
