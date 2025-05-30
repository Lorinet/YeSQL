import 'package:flutter/material.dart';
import 'package:phosphor_flutter/phosphor_flutter.dart';
import 'package:yesql_studio/app/colors.dart';

class Popup extends StatelessWidget {
  final bool success;
  final String text;

  Popup({required this.success, required this.text});

  @override
  Widget build(BuildContext context) {
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 24.0, vertical: 12.0),
      decoration: BoxDecoration(
        borderRadius: BorderRadius.circular(25.0),
        color: success ? AppColors.green : AppColors.red,
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          PhosphorIcon(success ? PhosphorIconsBold.checkCircle : PhosphorIconsBold.xCircle, color: Colors.white),
          SizedBox(width: 12.0),
          Text(text, style: TextStyle(color: Colors.white)),
        ],
      ),
    );
  }
}
