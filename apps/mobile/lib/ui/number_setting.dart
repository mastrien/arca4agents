import 'package:flutter/material.dart';

import '../theme.dart';

/// Interruptor e botões de mais e menos para um número de 1 a [max], ou desligado.
class NumberSetting extends StatelessWidget {
  final int? value;
  final int max;
  final String name;
  final (String, String) unit;
  final String hint;
  final ValueChanged<int?> onChanged;
  /// Se dá para desligar.
  final bool optional;
  const NumberSetting({super.key, 
    required this.value,
    required this.max,
    required this.name,
    required this.unit,
    required this.hint,
    required this.onChanged,
    this.optional = true,
  });

  static const _initial = 7;

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    final value = this.value;
    return Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      Row(children: [
        if (optional) ...[
          Switch(value: value != null, onChanged: (on) => onChanged(on ? _initial : null)),
          const SizedBox(width: 8),
        ],
        if (value == null)
          const Text('Desligado')
        else ...[
          IconButton(
            tooltip: 'Diminuir o $name',
            icon: const Icon(Icons.remove),
            onPressed: value > 1 ? () => onChanged(value - 1) : null,
          ),
          Text('$value ${value == 1 ? unit.$1 : unit.$2}'),
          IconButton(
            tooltip: 'Aumentar o $name',
            icon: const Icon(Icons.add),
            onPressed: value < max ? () => onChanged(value + 1) : null,
          ),
        ],
      ]),
      Text(hint, style: TextStyle(fontSize: 13, color: c.muted)),
    ]);
  }
}
