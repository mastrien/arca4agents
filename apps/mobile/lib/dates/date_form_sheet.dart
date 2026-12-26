import 'package:flutter/material.dart';

import '../store.dart';
import '../theme.dart';

/// Folha com um formulário curto: título, erro, campos e os botões de apagar, cancelar e salvar.
/// Fecha quando a gravação dá certo; se falha, mostra o erro da store e deixa corrigir.
Future<void> showDateFormSheet(
  BuildContext context, {
  required ArcaStore store,
  required String title,
  required List<Widget> Function(BuildContext context, StateSetter setState) fields,

  /// Mensagem do que está errado nos campos, ou nulo para gravar.
  String? Function()? validate,
  required Future<bool> Function() onSave,
  String deleteLabel = 'Apagar',

  /// Nulo ao criar: sem o botão de apagar.
  Future<bool> Function()? onDelete,
}) =>
    showModalBottomSheet<void>(
      context: context,
      isScrollControlled: true,
      useSafeArea: true,
      builder: (_) => _DateFormSheet(
        store: store,
        title: title,
        fields: fields,
        validate: validate,
        onSave: onSave,
        deleteLabel: deleteLabel,
        onDelete: onDelete,
      ),
    );

class _DateFormSheet extends StatefulWidget {
  final ArcaStore store;
  final String title;
  final List<Widget> Function(BuildContext context, StateSetter setState) fields;
  final String? Function()? validate;
  final Future<bool> Function() onSave;
  final String deleteLabel;
  final Future<bool> Function()? onDelete;

  const _DateFormSheet({
    required this.store,
    required this.title,
    required this.fields,
    required this.validate,
    required this.onSave,
    required this.deleteLabel,
    required this.onDelete,
  });

  @override
  State<_DateFormSheet> createState() => _DateFormSheetState();
}

class _DateFormSheetState extends State<_DateFormSheet> {
  String? _error;
  bool _busy = false;

  Future<void> _run(Future<bool> Function() action) async {
    setState(() {
      _busy = true;
      _error = null;
    });
    final ok = await action();
    if (!mounted) return;
    if (ok) {
      Navigator.pop(context);
    } else {
      setState(() {
        _busy = false;
        _error = widget.store.error;
      });
    }
  }

  Future<void> _save() async {
    final problem = widget.validate?.call();
    if (problem != null) {
      setState(() => _error = problem);
      return;
    }
    await _run(widget.onSave);
  }

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    final danger = Theme.of(context).colorScheme.error;
    final onDelete = widget.onDelete;
    return Padding(
      padding: EdgeInsets.fromLTRB(20, 18, 20, MediaQuery.viewInsetsOf(context).bottom + 20),
      child: SingleChildScrollView(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Text(widget.title, style: const TextStyle(fontSize: 17, fontWeight: FontWeight.w700)),
            const SizedBox(height: 12),
            if (_error != null) ...[
              Text(_error!, style: TextStyle(color: danger, fontSize: 13)),
              const SizedBox(height: 8),
            ],
            ...widget.fields(context, setState),
            const SizedBox(height: 16),
            Row(children: [
              if (onDelete != null)
                TextButton(
                  onPressed: _busy ? null : () => _run(onDelete),
                  child: Text(widget.deleteLabel, style: TextStyle(color: danger)),
                ),
              const Spacer(),
              TextButton(onPressed: () => Navigator.pop(context), child: const Text('Cancelar')),
              const SizedBox(width: 8),
              FilledButton(
                style: FilledButton.styleFrom(backgroundColor: c.accent),
                onPressed: _busy ? null : _save,
                child: const Text('Salvar'),
              ),
            ]),
          ],
        ),
      ),
    );
  }
}
