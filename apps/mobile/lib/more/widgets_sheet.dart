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
          Panel(
            child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
              const Text('Arca — Carrinho', style: TextStyle(fontSize: 15, fontWeight: FontWeight.w600)),
              const SizedBox(height: 4),
              Text(
                'Mostra até 5 tarefas do carrinho com sequência das diárias, prazos e atalho + para adicionar.',
                style: TextStyle(fontSize: 13, color: c.text2),
              ),
              const SizedBox(height: 10),
              FilledButton.tonalIcon(
                onPressed: () => pin(sheetContext, 'cart'),
                icon: const Icon(Icons.add_to_home_screen, size: 18),
                label: const Text('Adicionar à tela inicial'),
              ),
            ]),
          ),
          const SizedBox(height: 10),
          Panel(
            child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
              const Text('Arca — Agentes e resumo', style: TextStyle(fontSize: 15, fontWeight: FontWeight.w600)),
              const SizedBox(height: 4),
              Text(
                'Faixa de atenção, contadores clicáveis (Carrinho, Feito, Datas, Agentes) e sessões recentes.',
                style: TextStyle(fontSize: 13, color: c.text2),
              ),
              const SizedBox(height: 10),
              FilledButton.tonalIcon(
                onPressed: () => pin(sheetContext, 'agents'),
                icon: const Icon(Icons.add_to_home_screen, size: 18),
                label: const Text('Adicionar à tela inicial'),
              ),
            ]),
          ),
        ]),
      );
    },
  );
}
