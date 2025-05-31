import 'package:flutter/material.dart';
import 'package:yesql_studio/ui/spacer.dart';

import '../app/colors.dart';

enum ButtonVariant {
  mainButton(color: AppColors.orange, textStyle: TextStyle(
      fontWeight: FontWeight.w500, fontSize: 16, color: Colors.white), border: BorderSide(color: Colors.transparent, width: 0), borderRadius: 10),
  mainButtonRound(color: AppColors.orange, textStyle: TextStyle(
      fontWeight: FontWeight.w500, fontSize: 16, color: Colors.white), border: BorderSide(color: Colors.transparent, width: 0), borderRadius: 100),
  secondaryButton(color: AppColors.background, textStyle: TextStyle(
      fontWeight: FontWeight.w500, fontSize: 16, color: AppColors.dark), border: BorderSide(color: Colors.transparent, width: 0), borderRadius: 10),
  secondaryButtonRound(color: AppColors.background, textStyle: TextStyle(
      fontWeight: FontWeight.w500, fontSize: 16, color:  AppColors.dark), border: BorderSide(color: Colors.transparent, width: 0), borderRadius: 100),
  toolbarButton(color: AppColors.backgroundPopup, textStyle: TextStyle(
      fontWeight: FontWeight.normal, fontSize: 16, color: AppColors.black), border: BorderSide(color: Colors.transparent, width: 0), borderRadius: 6),
  mainToolbarButton(color: AppColors.greenCode, textStyle: TextStyle(
      fontWeight: FontWeight.normal, fontSize: 16, color: AppColors.black), border: BorderSide(color: Colors.transparent, width: 0), borderRadius: 14),
  mainToolbarBlueButton(color: AppColors.lightBlue, textStyle: TextStyle(
      fontWeight: FontWeight.normal, fontSize: 16, color: AppColors.black), border: BorderSide(color: Colors.transparent, width: 0), borderRadius: 14),
  mainToolbarOrangeButton(color: AppColors.orange, textStyle: TextStyle(
      fontWeight: FontWeight.normal, fontSize: 16, color: AppColors.black), border: BorderSide(color: Colors.transparent, width: 0), borderRadius: 14);

  final Color color;
  final TextStyle textStyle;
  final BorderSide border;
  final double borderRadius;

  const ButtonVariant({required this.color, required this.textStyle, required this.border, required this.borderRadius});
}

class Button extends StatelessWidget {
  final double? width;
  final double height;
  final VoidCallback? onPressed;
  final String? text;
  final Widget? icon;
  final bool iconAboveText;
  final ButtonVariant variant;

  Button({
    super.key,
    required this.onPressed,
    this.text,
    this.icon,
    this.width,
    this.height = 50.0,
    this.iconAboveText = false,
    this.variant = ButtonVariant.mainButton,
  });

  @override
  Widget build(BuildContext context) {
    return SizedBox(
        width: width,
        height: height,
        child: ElevatedButton(
          onPressed: onPressed,
          style: ElevatedButton.styleFrom(
            backgroundColor: variant.color,
            padding: EdgeInsets.zero,
            elevation: 0,
            shadowColor: Colors.transparent,
            shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(variant.borderRadius), side: variant.border),
          ),

          child: icon == null
              ? (text == null
                  ? Container()
                  : Text(
                      text!,
                      style: variant.textStyle,
                      textAlign: TextAlign.center,
                    ))
              : (text == null
                  ? IconTheme(
                      data: IconThemeData(color: variant.textStyle.color),
                      child: icon!)
                  : iconAboveText
                      ? Column(
                          mainAxisAlignment: MainAxisAlignment.center,
                          crossAxisAlignment: CrossAxisAlignment.center,
                          children: [
                              IconTheme(
                                  data: IconThemeData(
                                      color: variant.textStyle.color),
                                  child: icon!),
                              const WidgetSpacer(width: 7),
                              Text(
                                text!,
                                style: variant.textStyle,
                                textAlign: TextAlign.center,
                              ),
                            ])
                      : Row(
                          mainAxisAlignment: MainAxisAlignment.center,
                          children: [
                              IconTheme(
                                  data: IconThemeData(
                                      color: variant.textStyle.color),
                                  child: icon!),
                              const WidgetSpacer(width: 7),
                              Text(
                                text!,
                                style: variant.textStyle,
                                textAlign: TextAlign.center,
                              ),
                            ])),
        ));
  }
}
